//! A private hand filter must compare the risk of a new prize in HQ
//! with the R&D or Archives exposure it displaces.
use super::office::{Office, pool};
use trace7_rules::{
    Action, Kind, Phase,
    Side::{Corp, Runner},
    Uid,
};

fn archived(t: &mut Office, name: &str) -> Uid {
    let p = t.copy(name);
    let uid = p.uid;
    t.game.corp.discard.push(p);
    uid
}
fn pile(t: &Office, uid: Uid) -> bool {
    t.game.corp.deck.iter().any(|p| p.uid == uid)
}
fn buried(t: &Office, uid: Uid) {
    assert_eq!(t.game.corp.deck.last().unwrap().uid, uid)
}
fn dream(t: &mut Office, room: &str) {
    let source = t.put("let_them_dream", room);
    t.game.piece_mut(source).unwrap().advancement = 4;
    t.apply(Action::Score(source));
    t.settle();
    assert!(t.scored(source));
}

#[test]
fn protect_a_winning_access_in_each_pile_or_take_the_winning_score() {
    for zone in ["hq", "archives", "rd"] {
        let mut t = Office::listed(&[("jailbreak", 1)]);
        t.game.runner.points = 4;
        t.game.corp.clicks = 0;
        let target = match zone {
            "hq" => {
                let uid = t.add("send_a_message");
                t.add("let_them_dream");
                uid
            }
            "archives" => archived(&mut t, "send_a_message"),
            _ => t.top("send_a_message"),
        };
        dream(&mut t, "new");
        buried(&t, target);
    }
    let mut t = Office::listed(&[("jailbreak", 1)]);
    t.game.corp.points = 3;
    let winner = t.top("hybrid_release");
    t.top("send_a_message");
    dream(&mut t, "new");
    assert!(t.in_hq(winner));
}

#[test]
fn keep_one_target_when_only_rd_is_open_and_hide_both_when_hq_is_open() {
    for protected in [true, false] {
        let mut t = Office::listed(&[("jailbreak", 1)]);
        if protected {
            t.live("palisade", "hq");
        }
        let targets = [t.add("send_a_message"), t.add("send_a_message")];
        let sprint = t.add("sprint");
        let action = t
            .game
            .actions()
            .into_iter()
            .find(|a| matches!(a,Action::Play{uid,..}if *uid==sprint))
            .unwrap();
        t.apply(action);
        t.settle();
        assert_eq!(
            targets.iter().filter(|&&u| t.in_hq(u)).count(),
            usize::from(protected)
        );
    }
}

#[test]
fn stop_the_winning_points_in_hq_only_if_the_next_click_can_protect_them() {
    for clicks in 0..=1 {
        let mut t = Office::listed(&[("sure_gamble", 8)]);
        t.game.corp.points = t.game.goal - 3;
        t.game.runner.points = t.game.goal - 1;
        t.game.corp.clicks = clicks;
        let wall = t.live("tatu_bola", "new");
        let room = t.site(wall);
        let point = t.top("hybrid_release");
        dream(&mut t, &room);
        if clicks > 0 {
            t.turn(clicks);
            assert_eq!(t.site(point), room);
        } else {
            buried(&t, point);
        }
    }
}

#[test]
fn bury_the_only_long_agenda_when_it_leaves_a_faster_target_in_rd() {
    let mut t = Office::listed(&[("sure_gamble", 8)]);
    t.game.corp.clicks = 1;
    let exposed = t.add("send_a_message");
    t.add("hedge_fund");
    t.top("architect_deployment_test");
    dream(&mut t, "new");
    buried(&t, exposed);
}

fn op(t: &mut Office, name: &str) {
    let op = t.add(name);
    let offer = t
        .game
        .actions()
        .into_iter()
        .find(|a| matches!(a, Action::Play{uid,..} if *uid==op))
        .unwrap();
    t.apply(offer);
    t.settle();
}

fn doctor(t: &mut Office) -> Uid {
    let uid = t.put("spin_doctor", "new");
    let rez = t
        .game
        .actions()
        .into_iter()
        .find(|a| matches!(a,Action::Rez{uid:u,..} if *u==uid))
        .unwrap();
    t.apply(rez);
    t.settle();
    uid
}

fn stolen(t: &mut Office) -> Uid {
    let mut p = t.copy("next_big_thing");
    p.faceup = true;
    p.agenda = 1;
    let uid = p.uid;
    t.game.runner.points = p.id.card().points.unwrap();
    t.game.runner.scored.push(p);
    uid
}
fn steal_points(t: &mut Office) {
    let mut p = t.copy("send_a_message");
    p.faceup = true;
    t.game.runner.points = 3;
    t.game.runner.scored.push(p);
}
fn points(t: &mut Office, extra: bool) {
    for _ in 0..2 {
        let mut p = t.copy("offworld_office");
        p.faceup = true;
        t.game.corp.scored.push(p);
    }
    t.game.corp.points = 4;
    if extra {
        let mut p = t.copy("false_lead");
        p.faceup = true;
        t.game.corp.scored.push(p);
        t.game.corp.points += 1;
    }
}
fn discard(t: &mut Office) {
    t.game.corp.clicks = 0;
    t.game.phase = Phase::Discard;
    for _ in 0..12 {
        if t.game.phase != Phase::Discard {
            return;
        }
        t.memory = Default::default();
        t.step();
    }
    panic!("discard not settled")
}
pub(super) fn window(t: &mut Office, watch: Option<Uid>) {
    if t.game.combined() {
        t.game.reopen_response(Runner).unwrap();
    }
    t.game.phase = if watch.is_some() {
        Phase::End
    } else {
        Phase::Response
    };
    let mut offered = false;
    for _ in 0..32 {
        if t.game.winner.is_some() || t.game.phase == Phase::Action || t.game.active != Corp {
            break;
        }
        if t.game.side == Corp {
            offered |= watch.is_some_and(|u| {
                t.game
                    .actions()
                    .iter()
                    .any(|a| matches!(a,Action::Ability{uid,..}if *uid==u))
            });
            t.step();
        } else {
            t.pass();
        }
    }
    assert!(watch.is_none() || offered);
}
fn approach(t: &mut Office, name: &str) {
    t.game.side = Runner;
    t.game.active = Runner;
    t.game.phase = Phase::Action;
    t.memory = Default::default();
    t.apply(Action::Run(name.into()));
    let mut reached = false;
    for _ in 0..40 {
        let v = t.observe();
        if v.phase == "approach-server" {
            reached = true
        }
        if reached && matches!(v.phase, "breach" | "access") {
            return;
        }
        if t.game.run.is_none() {
            assert!(reached);
            return;
        }
        if v.side.is_corp() {
            t.step();
        } else {
            let m = t.game.actions();
            let a = m.iter().find(|a| **a == Action::Continue).unwrap_or(&m[0]);
            t.apply(a.clone());
        }
    }
    panic!("approach did not settle")
}

#[test]
fn a_stolen_draw_and_recycle_ability_requires_four_cards_and_keeps_a_scoring_target() {
    for depth in [3, 4, 8] {
        let mut t = Office::listed(&[("docklands_pass", 2)]);
        let source = stolen(&mut t);
        t.game.corp.deck.truncate(depth);
        let keep = t.add("offworld_office");
        let surplus = t.add("send_a_message");
        t.turn(1);
        assert_eq!(t.piece(source).agenda, i16::from(depth < 4));
        if depth >= 4 {
            assert!(t.in_hq(keep));
            assert!(pile(&t, surplus));
            assert_eq!(t.game.corp.hand.len(), 5);
        }
    }
}

#[test]
fn shuffle_even_the_last_agenda_if_only_hq_can_lose() {
    let mut t = Office::listed(&[("sure_gamble", 8)]);
    stolen(&mut t);
    t.game.runner.points = t.game.goal - 2;
    t.live("palisade", "rd");
    let target = t.add("offworld_office");
    for _ in 0..3 {
        t.add("hedge_fund");
    }
    t.own = pool(&[
        ("next_big_thing", 1),
        ("palisade", 1),
        ("hedge_fund", 11),
        ("offworld_office", 1),
    ]);
    t.turn(1);
    assert!(pile(&t, target));
}

#[test]
fn reserve_each_archives_slot_for_a_prize_and_protect_them_on_approach() {
    for waiting in 0..=2 {
        let mut t = Office::new();
        doctor(&mut t);
        for _ in 0..waiting {
            archived(&mut t, "offworld_office");
        }
        let keep = t.add("false_lead");
        let long = [t.add("send_a_message"), t.add("send_a_message")];
        for _ in 0..3 {
            t.add("hedge_fund");
        }
        discard(&mut t);
        assert!(t.in_hq(keep));
        assert_eq!(long.iter().filter(|&&x| !t.in_hq(x)).count(), 2 - waiting);
        approach(&mut t, "archives");
        assert_eq!(long.iter().filter(|&&x| pile(&t, x)).count(), 2 - waiting);
        assert!(
            t.game
                .corp
                .discard
                .iter()
                .all(|p| p.id.card().kind != Kind::Agenda)
        );
    }
}

#[test]
fn draw_out_of_a_flood_only_if_rd_can_still_fund_the_following_mandatory_draw() {
    for shallow in [false, true] {
        let mut t = Office::new();
        let source = t.put("spin_doctor", "new");
        for _ in 0..4 {
            t.add("send_a_message");
        }
        if shallow {
            t.game.corp.deck.truncate(3);
        }
        window(&mut t, None);
        assert_eq!(t.piece(source).rezzed, !shallow);
    }
}

#[test]
fn vacate_the_only_scoring_remote_without_forcing_a_losing_draw() {
    for depth in [1, 2, 8] {
        let mut t = Office::listed(&[("sure_gamble", 8)]);
        t.identity("earth_station_sea_headquarters");
        let ice = t.live("pharos", "new");
        let site = t.site(ice);
        let source = t.put("spin_doctor", &site);
        let agenda = t.add("send_a_message");
        for _ in 0..4 {
            t.add("hedge_fund");
        }
        for _ in 0..2 {
            archived(&mut t, "hedge_fund");
        }
        t.game.corp.deck.truncate(depth);
        t.turn(3);
        if depth < 2 {
            assert!(t.game.corp.discard.iter().any(|p| p.uid == source));
        } else {
            assert!(t.game.corp.removed.iter().any(|p| p.uid == source));
        }
        assert_eq!(t.game.corp.deck.len(), depth);
        assert_eq!(t.site(agenda), site);
        assert_eq!(t.piece(agenda).advancement, 2);
        assert!(t.game.winner.is_none());
    }
}

#[test]
fn remove_only_the_winning_hq_prize_and_keep_the_second_asset_hidden() {
    for threatened in [false, true] {
        let mut t = Office::new();
        let a = t.put("moon_pool", "new");
        let b = t.put("moon_pool", "new");
        if threatened {
            steal_points(&mut t);
        }
        let win = t.add("send_a_message");
        let keep = t.add("false_lead");
        approach(&mut t, "hq");
        assert!(if threatened {
            pile(&t, win)
        } else {
            t.in_hq(win)
        });
        assert!(t.in_hq(keep));
        assert_eq!(
            t.game
                .servers
                .iter()
                .flat_map(|s| &s.root)
                .filter(|p| [a, b].contains(&p.uid) && !p.rezzed)
                .count(),
            if threatened { 1 } else { 2 }
        );
    }
}

#[test]
fn reserve_enough_recycle_slots_for_an_extra_hq_access_and_an_archives_prize() {
    let mut t = Office::new();
    t.put("moon_pool", "new");
    t.rig("docklands_pass");
    steal_points(&mut t);
    let waiting = archived(&mut t, "offworld_office");
    let win = t.add("offworld_office");
    let keep = t.add("false_lead");
    approach(&mut t, "hq");
    assert!(pile(&t, waiting));
    assert!(pile(&t, win));
    assert!(t.in_hq(keep));
}

#[test]
fn retain_the_winning_recycle_target_over_a_shorter_lower_value_agenda() {
    let mut t = Office::new();
    points(&mut t, false);
    doctor(&mut t);
    t.live("moon_pool", "new");
    t.game.corp.credits = 2;
    let win = t.add("offworld_office");
    let short = t.add("false_lead");
    let long = t.add("send_a_message");
    for _ in 0..2 {
        t.add("hedge_fund");
    }
    discard(&mut t);
    assert!(t.in_hq(win));
    for uid in [short, long] {
        assert!(t.game.corp.discard.iter().any(|p| p.uid == uid));
    }
    t.game.side = Corp;
    t.game.active = Corp;
    t.game.phase = Phase::Response;
    t.game.combine().unwrap();
    t.turn(3);
    assert_eq!(t.game.winner, Some(Corp));
    assert!(t.scored(win));
}

#[test]
fn seed_a_facedown_winning_prize_for_the_next_score_only_if_archives_is_protected() {
    for protected in [false, true] {
        let mut t = Office::new();
        t.put("regenesis", "new");
        if protected {
            doctor(&mut t);
        }
        let prize = t.add("send_a_message");
        while t.game.corp.hand.len() < 6 {
            t.add("hedge_fund");
        }
        discard(&mut t);
        if protected {
            assert!(
                t.game
                    .corp
                    .discard
                    .iter()
                    .any(|p| p.uid == prize && !p.faceup)
            );
            approach(&mut t, "archives");
            assert!(pile(&t, prize));
        } else {
            assert!(t.in_hq(prize));
        }
    }
}

#[test]
fn defend_archives_without_sacrificing_the_only_target_in_hq() {
    let mut t = Office::new();
    t.put("moon_pool", "new");
    let prize = archived(&mut t, "send_a_message");
    let keep = t.add("longevity_serum");
    approach(&mut t, "archives");
    assert!(pile(&t, prize));
    assert!(t.in_hq(keep));
}

#[test]
fn spend_the_archived_prize_on_the_final_counter_without_sacrificing_the_hq_target() {
    let mut t = Office::new();
    t.game.corp.clicks = 0;
    t.put("moon_pool", "new");
    let target = t.put("false_lead", "new");
    t.game.piece_mut(target).unwrap().advancement = 2;
    let spare = archived(&mut t, "send_a_message");
    let keep = t.add("longevity_serum");
    window(&mut t, None);
    assert!(pile(&t, spare));
    assert!(t.scored(target));
    assert!(t.in_hq(keep));
}

#[test]
fn trade_hq_safety_for_the_winning_score_only_when_the_whole_line_can_be_preserved() {
    for winning in [false, true] {
        let mut t = Office::new();
        if winning {
            points(&mut t, true);
        }
        let agenda = t.add("false_lead");
        let tool = t.add("nanomanagement");
        op(&mut t, "sprint");
        if winning {
            assert!(t.in_hq(agenda));
            assert!(t.in_hq(tool));
        } else {
            assert!(pile(&t, agenda));
        }
        assert_eq!(t.game.corp.hand.len(), 3);
    }
}

#[test]
fn keep_a_faceup_archives_target_only_if_the_install_can_score_immediately() {
    for short in [false, true] {
        let mut t = Office::new();
        let source = doctor(&mut t);
        t.add("kakurenbo");
        let prize = archived(
            &mut t,
            if short {
                "elivagar_bifurcation"
            } else {
                "send_a_message"
            },
        );
        t.game.piece_mut(prize).unwrap().faceup = true;
        t.game.corp.clicks = 0;
        window(&mut t, Some(source));
        if short {
            assert!(t.game.corp.discard.iter().any(|p| p.uid == prize));
        } else {
            assert!(pile(&t, prize));
        }
    }
}

#[test]
fn hold_the_advancement_fuel_until_an_archives_attack() {
    let mut t = Office::new();
    let source = doctor(&mut t);
    t.put("moon_pool", "new");
    t.add("false_lead");
    let spare = archived(&mut t, "send_a_message");
    t.game.corp.clicks = 0;
    window(&mut t, Some(source));
    assert!(t.game.corp.discard.iter().any(|p| p.uid == spare));
    assert!(
        t.game
            .servers
            .iter()
            .any(|s| s.root.iter().any(|p| p.uid == source))
    );
    approach(&mut t, "archives");
    assert!(pile(&t, spare));
}

#[test]
fn keep_the_only_accelerator_even_without_a_second_archives_rescue() {
    let mut t = Office::new();
    let pool = t.add("moon_pool");
    let spare = t.add("hedge_fund");
    let prize = t.add("false_lead");
    t.add("fujii_asset_retrieval");
    t.add("fujii_asset_retrieval");
    op(&mut t, "hansei_review");
    assert!(t.game.corp.discard.iter().any(|p| p.uid == spare));
    assert!(t.in_hq(pool));
    t.turn(3);
    assert!(t.scored(prize));
}

#[test]
fn keep_the_delayed_install_only_with_both_the_ice_and_long_agenda() {
    for missing in ["ice", "agenda", "neither"] {
        let mut t = Office::new();
        let op_id = t.add("mitosis");
        let asset = t.add("phat_gioan_baotixita");
        if missing != "ice" {
            t.add("palisade");
        }
        if missing != "agenda" {
            t.add("send_a_message");
        }
        op(&mut t, "mindscaping");
        if missing == "neither" {
            assert!(t.in_hq(op_id));
            assert!(pile(&t, asset));
        } else {
            assert!(pile(&t, op_id));
            assert!(t.in_hq(asset));
        }
    }
}

#[test]
fn keep_both_hits_for_a_runner_who_can_survive_one() {
    let mut t = Office::standard();
    t.game.corp.points = 4;
    t.game.corp.credits = 10;
    t.game.corp.clicks = 0;
    t.game.runner.credits = 0;
    for _ in 0..4 {
        t.add("sure_gamble");
        t.add("hedge_fund");
    }
    let first = t.add("measured_response");
    let second = t.add("measured_response");
    t.apply(Action::EndTurn);
    t.settle();
    assert!(t.in_hq(first) && t.in_hq(second));
    t.apply(Action::Run("archives".into()));
    t.settle();
    t.game.runner.clicks = 0;
    t.apply(Action::EndTurn);
    t.settle();
    t.turn(3);
    assert_eq!(t.game.winner, Some(Corp));
}

#[test]
fn bank_a_single_net_hit_until_another_can_finish_the_attack() {
    let mut t = Office::standard();
    t.game.last_runner.attempted = true;
    t.add("sure_gamble");
    let held = t.add("neural_emp");
    t.turn(1);
    assert!(t.in_hq(held));
    t.next_turn();
    t.game.last_runner.attempted = true;
    t.add("neural_emp");
    t.turn(2);
    assert_eq!(t.game.winner, Some(Corp));
}

#[test]
fn move_the_identity_run_tax_only_after_building_a_scoring_room() {
    let mut t = Office::standard();
    t.identity("earth_station_sea_headquarters");
    t.game.corp.credits = 9;
    t.game.corp.clicks = 1;
    assert_ne!(t.pick().id, Some(t.game.corp.identity.id));
    t.put("ice_wall", "new");
    assert_eq!(t.act().id, Some(t.game.corp.identity.id));
    assert_eq!(t.game.corp.identity.face, 1);
}

#[test]
fn a_single_remote_still_needs_a_score_that_fits_the_remaining_clicks() {
    for occupied in [false, true] {
        let mut t = Office::standard();
        t.identity("earth_station_sea_headquarters");
        let wall = t.live("pharos", "new");
        let room = t.site(wall);
        if occupied {
            t.put("regolith_mining_license", &room);
        }
        t.game.corp.credits = 10;
        t.game.corp.clicks = 1;
        t.add("sds_drone_deployment");
        let short = t.add("eminent_domain");
        assert_eq!(t.pick().card, t.handle(short));
    }
}

#[test]
fn a_remote_toll_cannot_guard_a_score_if_hq_resets_it_for_free() {
    let mut t = Office::standard();
    t.identity("earth_station_sea_headquarters");
    t.game.corp.identity.face = 1;
    let agenda = t.put("eminent_domain", "new");
    let room = t.site(agenda);
    let tax = |t: &Office| {
        let v = t.observe();
        let seat = crate::Seat::new(&v, &t.memory, t.context());
        seat.defense_at(&room, 0).0
    };
    assert_eq!(tax(&t), 0.);
    t.live("ice_wall", "hq");
    assert_eq!(tax(&t), 6.);
}

#[test]
fn search_and_install_under_a_lock_needs_a_real_scoring_room() {
    let mut t = Office::standard();
    t.game.serial = 3;
    t.game.corp.hand.clear();
    t.game.corp.credits = 9;
    t.game.corp.clicks = 1;
    t.own = pool(&[
        ("project_beale", 1),
        ("digital_rights_management", 1),
        ("hedge_fund", 8),
    ]);
    let target = t.top("project_beale");
    let source = t.add("digital_rights_management");
    let offered = t.handle(source);
    assert_ne!(t.pick().card, offered);
    let wall = t.live("lotus_field", "new");
    t.own.insert(trace7_rules::id("lotus_field").unwrap(), 1);
    assert_eq!(t.pick().card, offered);
    t.act();
    assert_eq!(t.site(target), t.site(wall));
    assert_eq!(t.game.corp.points, 0);
}

#[test]
fn the_install_batch_counts_cards_and_declines_an_exposed_agenda() {
    let mut t = Office::standard();
    t.game.corp.hand.clear();
    t.game.corp.credits = 4;
    let source = t.add("fast_break");
    let offered = t.handle(source);
    assert_ne!(t.pick().card, offered);
    t.top("hedge_fund");
    let agenda = t.top("send_a_message");
    t.top("hedge_fund");
    for name in ["project_beale", "hostile_takeover", "hostile_takeover"] {
        let mut stolen = t.copy(name);
        stolen.faceup = true;
        t.game.runner.points += stolen.id.card().points.unwrap();
        t.game.runner.scored.push(stolen);
        if t.game.runner.scored.len() == 2 {
            // Two draws for two credits and an action do not repay
            // the operation without a profitable install in hand.
            assert_ne!(t.pick().card, offered);
        }
    }
    assert_eq!(t.game.runner.points, 4);
    assert_eq!(t.pick().card, offered);
    t.act();
    assert_eq!(t.game.corp.hand.len(), 3);
    assert!(t.game.corp.hand.iter().any(|p| p.uid == agenda));
    assert_eq!(t.game.corp.credits, 3);
}

#[test]
fn preserve_score_clicks_when_replacing_a_recycler_with_two_abilities() {
    let mut t = Office::listed(&[("sure_gamble", 8)]);
    t.identity("earth_station_sea_headquarters");
    let wall = t.live("pharos", "new");
    let room = t.site(wall);
    let source = t.live("jackson_howard", &room);
    archived(&mut t, "hedge_fund");
    let prize = t.add("breaking_news");
    t.game.corp.credits = 8;
    t.game.corp.clicks = 3;
    let v = t.observe();
    let actions: Vec<_> = v
        .offers
        .iter()
        .filter(|a| a.card == t.handle(source))
        .map(|a| (a.kind, a.ability_id, a.click_cost))
        .collect();
    assert!(actions.len() >= 2, "{actions:?}");
    t.turn(3);
    assert!(t.scored(prize));
    assert!(t.game.corp.removed.iter().any(|p| p.uid == source));
}

#[test]
fn score_with_two_expended_agendas_only_if_both_can_be_rescued() {
    for waiting in [false, true] {
        let mut t = Office::standard();
        t.game.corp.credits = 14;
        t.put("spin_doctor", "new");
        if waiting {
            archived(&mut t, "offworld_office");
        }
        let copies: Vec<_> = (0..3)
            .map(|_| t.add("slash_and_burn_agriculture"))
            .collect();
        t.turn(3);
        assert_eq!(copies.iter().any(|&p| t.scored(p)), !waiting);
        if !waiting {
            approach(&mut t, "archives");
            assert_eq!(copies.iter().filter(|&&p| pile(&t, p)).count(), 2);
            assert!(
                t.game
                    .corp
                    .discard
                    .iter()
                    .all(|p| p.id.card().kind != Kind::Agenda)
            );
        }
    }
}

#[test]
fn spend_both_expends_on_the_larger_score_across_archive_handle_changes() {
    let mut t = Office::standard();
    t.game.corp.credits = 8;
    t.game.corp.clicks = 2;
    t.live("spin_doctor", "new");
    let small = t.put("off_the_books", "new");
    let large = t.put("send_a_message", "new");
    t.game.piece_mut(large).unwrap().advancement = 1;
    t.add("slash_and_burn_agriculture");
    t.add("slash_and_burn_agriculture");
    // One expend plus an ordinary advance would finish only the smaller
    // prize. Two expends can finish the three-point agenda immediately.
    assert_eq!(t.act().kind, "expend");
    assert_eq!(t.piece(large).advancement, 3);
    assert_eq!(t.piece(small).advancement, 0);
    t.turn(1);
    assert!(t.scored(large));
}
