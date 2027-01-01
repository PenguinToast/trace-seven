//! Resource income, access, persistent restrictions and paid actions.
use super::*;
use crate::Event;

fn runner_start(b: &mut Board) {
    b.game.begin_turn(Runner).unwrap();
    settle(b);
    finish(b);
}

fn install_attempt(b: &mut Board, print: &str) -> Uid {
    let uid = hand(b, print);
    runner::install_free(&mut b.game, uid).unwrap();
    settle(b);
    uid
}

// Resources:11
#[test]
fn human_first_collects_from_both_seats_but_the_source_only_taxes_a_theft() {
    let mut b = board();
    let source = rig(&mut b, "the_source");
    rig(&mut b, "human_first");
    let in_hq = hand(&mut b, "hostile_takeover");
    b.game.runner.credits = 2;
    b.run("hq");
    finish(&mut b);
    assert!(has(&b.game.corp.hand, in_hq) && installed(&b, source));
    b.game.runner.credits += 1;
    b.run("hq");
    steal(&mut b);
    // Resolve the Source's self-trash before collecting Human First.
    choose(&mut b, source);
    finish(&mut b);
    assert!(has(&b.game.runner.scored, in_hq));
    assert_eq!(b.game.runner.credits, 1);
    assert!(has(&b.game.runner.discard, source));
    active(&mut b, Corp);
    let office = agenda(&mut b, "offworld_office", "new");
    score(&mut b, office);
    assert!(has(&b.game.corp.scored, office));
    assert_eq!(b.game.runner.credits, 3);
}

// Resources:61
#[test]
fn daeg_can_turn_the_fourth_power_on_kasi_into_a_point_outside_a_run() {
    let mut b = board();
    let kasi = rig(&mut b, "kasi_string");
    rig(&mut b, "daeg_first_net_cat");
    edit(&mut b, kasi).power = 3;
    let agenda = hand(&mut b, "hostile_takeover");
    b.game.award(agenda, Runner).unwrap();
    settle(&mut b);
    assert!(b.game.run.is_none());
    choose(&mut b, kasi);
    assert!(has(&b.game.runner.scored, agenda) && has(&b.game.runner.scored, kasi));
    assert_eq!(b.game.runner.points, 2);
}

// Resources:73
#[test]
fn beckman_and_zona_leave_immediately_on_tagged_status_even_without_tag_tokens() {
    let mut b = board();
    let beckman = rig(&mut b, "rachel_beckman");
    runner_start(&mut b);
    assert_eq!(b.game.runner.clicks, 5);
    let zona = rig(&mut b, "zona_sul_shipping");
    rig(&mut b, "paparazzi");
    // The install creates two simultaneous mandatory reactions.
    choose(&mut b, beckman);
    finish(&mut b);
    assert_eq!(b.game.runner.tags, 0);
    assert!(has(&b.game.runner.discard, beckman) && has(&b.game.runner.discard, zona));
    runner_start(&mut b);
    assert_eq!(b.game.runner.clicks, 4);
    for print in ["rachel_beckman", "zona_sul_shipping"] {
        let uid = install_attempt(&mut b, print);
        assert!(has(&b.game.runner.discard, uid));
    }
}

// Resources:88
#[test]
fn temporary_tags_and_suppressed_abilities_are_rechecked_as_soon_as_the_window_changes() {
    let mut b = board();
    set_identity(&mut b, "acme_consulting_the_truth_you_need");
    let zona = rig(&mut b, "zona_sul_shipping");
    live(&mut b, "ice_wall", "rd");
    active(&mut b, Runner);
    b.run("rd");
    finish(&mut b);
    assert!(has(&b.game.runner.discard, zona));
    assert_eq!(b.game.runner.tags, 0);
    let beckman = rig(&mut b, "rachel_beckman");
    b.game.runner_state.muted.push((beckman, b.game.serial));
    b.game.tag(1).unwrap();
    settle(&mut b);
    assert!(installed(&b, beckman));
    b.game.runner_state.muted.clear();
    runner_start(&mut b);
    assert!(has(&b.game.runner.discard, beckman));
}

// Resources:106
#[test]
fn manuel_receives_a_second_rd_access_from_the_informants_tagged_status() {
    let mut b = board();
    rig(&mut b, "manuel_lattes_de_moura");
    let host = rig(&mut b, "kati_jones");
    active(&mut b, Corp);
    let op = hand(&mut b, "mca_informant");
    choose(&mut b, op);
    if offered(&b, host) {
        choose(&mut b, host);
    }
    assert_eq!(b.game.runner.tags, 0);
    active(&mut b, Runner);
    let second = top(&mut b, "hostile_takeover");
    top(&mut b, "hedge_fund");
    b.run("rd");
    steal(&mut b);
    finish(&mut b);
    assert!(has(&b.game.runner.scored, second));
}

// Resources:120
#[test]
fn chrome_parlor_only_prevents_the_cybernetic_install_damage() {
    let mut b = board();
    let card = hand(&mut b, "sure_gamble");
    rig(&mut b, "chrome_parlor");
    rig(&mut b, "brain_cage");
    assert_eq!(b.game.runner.core, 0);
    assert!(has(&b.game.runner.hand, card));
    b.game.damage(1, Damage::Core).unwrap();
    settle(&mut b);
    assert_eq!(b.game.runner.core, 1);
    assert!(has(&b.game.runner.discard, card));
}

// Resources:204
#[test]
fn jackpot_pays_on_access_and_aaron_collects_both_theft_and_score_counters() {
    let mut b = board();
    let bank = rig(&mut b, "jackpot");
    let aaron = rig(&mut b, "aaron_marron");
    trigger(&mut b, bank, Event::TurnStarted);
    boolean(&mut b, true);
    let stolen = hand(&mut b, "hostile_takeover");
    b.run("hq");
    steal(&mut b);
    if offered(&b, bank) {
        choose(&mut b, bank);
    }
    identity::amount(&mut b, 1);
    finish(&mut b);
    assert!(has(&b.game.runner.scored, stolen));
    assert!(has(&b.game.runner.discard, bank));
    assert_eq!(b.game.runner.credits, 31);
    assert_eq!(piece(&b, aaron).power, 2);
    active(&mut b, Corp);
    let target = agenda(&mut b, "hostile_takeover", "new");
    score(&mut b, target);
    assert_eq!(piece(&b, aaron).power, 4);
}

// Resources:220
#[test]
fn dadiana_stops_at_six_and_deals_three_meat_if_installation_empties_the_pool() {
    let mut b = board();
    let source = rig(&mut b, "dadiana_chacon");
    b.game.runner.credits = 5;
    for _ in 0..2 {
        runner_start(&mut b);
        assert_eq!(b.game.runner.credits, 6);
    }
    trash(&mut b, source);
    let second = hand(&mut b, "dadiana_chacon");
    for _ in 0..3 {
        hand(&mut b, "sure_gamble");
    }
    b.game.runner.credits = piece(&b, second).id.card().cost.unwrap();
    choose(&mut b, second);
    assert!(has(&b.game.runner.discard, second));
    assert!(b.game.runner.hand.is_empty());
}

// Resources:237
#[test]
fn order_of_sol_pays_only_once_and_refreshes_on_the_corps_turn() {
    let mut b = board();
    rig(&mut b, "order_of_sol");
    b.game.runner.credits = 0;
    runner_start(&mut b);
    assert_eq!(b.game.runner.credits, 1);
    pay::debit(&mut b.game, 1).unwrap();
    settle(&mut b);
    assert_eq!(b.game.runner.credits, 0);
    b.game.begin_turn(Corp).unwrap();
    settle(&mut b);
    finish(&mut b);
    assert_eq!(b.game.runner.credits, 1);
}

// Resources:250
#[test]
fn ghost_runner_funds_a_run_but_not_an_ordinary_payment_before_it() {
    let mut b = board();
    let source = rig(&mut b, "ghost_runner");
    b.game.runner.credits = 0;
    assert_eq!(pay::ordinary(&b.game), 0);
    run::begin(&mut b.game, "hq", 0, None, trace7_cards::Run::ANY).unwrap();
    pay::debit(&mut b.game, 3).unwrap();
    settle(&mut b);
    assert_eq!(b.game.runner.credits, 0);
    assert!(has(&b.game.runner.discard, source));
}

// Resources:261
#[test]
fn archives_charges_crypt_but_slums_cannot_replace_trashing_from_archives() {
    let mut b = board();
    let crypt = rig(&mut b, "crypt");
    let pad = identity::discard(&mut b, "pad_campaign");
    rig(&mut b, "salsette_slums");
    b.run("archives");
    for _ in 0..16 {
        assert!(
            !b.offers()
                .iter()
                .any(|a| a["accessSource"] == "salsette_slums")
        );
        if b.game.phase == Phase::Action {
            break;
        }
        if b.game.actions().contains(&Action::Answer(true)) {
            boolean(&mut b, true);
        } else {
            b.choose(|a| a["kind"] == "continue" || a["access"] == "leave");
        }
    }
    assert_eq!(b.game.phase, Phase::Action);
    assert_eq!(piece(&b, crypt).virus, 1);
    assert!(has(&b.game.corp.discard, pad));
    assert_eq!(b.game.runner.credits, 30);
}

// Resources:276
#[test]
fn wasteland_only_pays_for_technical_writer_before_friend_of_a_friend() {
    let mut b = board();
    rig(&mut b, "wasteland");
    let writer = rig(&mut b, "technical_writer");
    rig(&mut b, "corroder");
    rig(&mut b, "security_chip");
    let friend = rig(&mut b, "friend_of_a_friend");
    activate(&mut b, writer);
    assert!(has(&b.game.runner.discard, writer));
    assert_eq!(b.game.runner.credits, 33);
    ability(&mut b, friend, 1);
    assert!(has(&b.game.runner.discard, friend));
    assert_eq!(b.game.runner.credits, 42);
    assert_eq!(b.game.runner.tags, 1);
    assert_eq!(b.game.runner.clicks, 2);
}

// Resources:351
#[test]
fn each_connection_can_enable_globalsec_and_reduce_jaks_install_price() {
    for print in ["the_helpful_ai", "maxwell_james", "the_archivist"] {
        let mut b = board();
        let clearance = hand(&mut b, "globalsec_security_clearance");
        assert!(!offered(&b, clearance));
        rig(&mut b, print);
        assert!(offered(&b, clearance));
        let jak = hand(&mut b, "jak_sinclair");
        choose(&mut b, jak);
        assert!(installed(&b, jak));
        assert_eq!(b.game.runner.credits, 29);
    }
}

// Resources:365
#[test]
fn jaks_free_run_prevents_corroder_only_for_the_duration_of_that_run() {
    let mut b = board();
    let jak = rig(&mut b, "jak_sinclair");
    let breaker = rig(&mut b, "corroder");
    live(&mut b, "ice_wall", "hq");
    active(&mut b, Runner);
    b.hold(Runner, "encounter-ice");
    trigger(&mut b, jak, Event::TurnStarted);
    boolean(&mut b, true);
    destination(&mut b, "hq");
    through(&mut b, |b| {
        b.game.window() == Some("encounter-ice") && b.game.side == Runner
    });
    assert!(!offered(&b, breaker));
    finish(&mut b);
    assert!(b.game.this_turn.successful.is_empty());
    b.run("hq");
    during(&mut b, |a| {
        a["id"] == "corroder" && a["dynamic"] == "auto-pump-and-break"
    });
    finish(&mut b);
    assert_eq!(b.game.this_turn.successful.servers(), ["hq"]);
}
