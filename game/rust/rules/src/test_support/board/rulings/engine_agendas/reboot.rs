use super::*;
use crate::Event;

fn activate_start(b: &mut Board, uid: Uid, pay: bool) {
    b.game.trigger(uid, Event::TurnStarted).unwrap();
    settle(b);
    exact(b, Action::Answer(pay));
    resolve(b, |_, _| None);
}

#[test]
fn an_unadvanced_hidden_agenda_can_be_declined_then_scored_on_the_next_offer() {
    let mut b = setup(Corp);
    let uid = install(&mut b, "reboot_gish_gallop", "new");
    finish(&mut b);
    assert!(!piece(&b, uid).faceup && !b.game.actions().contains(&Action::Score(uid)));
    activate_start(&mut b, uid, false);
    assert!(installed(&b, uid));
    b.game.serial += 1;
    activate_start(&mut b, uid, true);
    assert!(has(&b.game.corp.scored, uid));
}
#[test]
fn one_payment_protects_both_accesses_but_the_offer_never_returns() {
    let mut b = setup(Runner);
    let uid = top(&mut b, "reboot_plausible_deniability");
    let initial = b.game.corp.credits;
    for _ in 0..2 {
        start_run(&mut b, "rd");
        resolve(&mut b, |b, _| accept(b).or_else(|| take(b)));
        assert_eq!(b.game.corp.credits, initial - 2);
        assert_eq!(b.game.corp.deck[0].uid, uid);
    }
    b.game.serial += 1;
    start_run(&mut b, "rd");
    resolve(&mut b, |b, _| accept(b).or_else(|| take(b)));
    assert!(has(&b.game.runner.scored, uid));
    assert_eq!(b.game.corp.credits, initial - 2);
}

#[test]
fn declining_the_hq_defense_does_not_spend_the_once_per_game_protection() {
    let mut b = board(Runner);
    let uid = hand(&mut b, "reboot_plausible_deniability");
    let initial = b.game.corp.credits;
    start_run(&mut b, "hq");
    let mut asked = false;
    resolve(&mut b, |b, _| {
        if let Some(i) = next(b, Action::Answer(false)) {
            asked = true;
            return Some(i);
        }
        take(b)
    });
    assert!(asked && has(&b.game.runner.scored, uid));
    assert_eq!(b.game.corp.credits, initial);
    assert!(b.game.protected_titles.is_empty());
}
#[test]
fn the_grip_cost_requires_a_surviving_card_after_damage_costs() {
    let mut b = board(Runner);
    let uid = install(&mut b, "reboot_mindmap_optimization", "new");
    let remote = site(&b, uid);
    b.game.runner.core = 1;
    let p = piece(&b, uid);
    assert_eq!(b.game.requirement(p), p.id.card().advancement.unwrap() - 1);
    start_run(&mut b, &remote);
    resolve(&mut b, |b, _| take(b));
    assert!(installed(&b, uid));
    let card_to_pay = hand(&mut b, "sure_gamble");
    let muscle = live(&mut b, "ben_musashi", &remote);
    hand(&mut b, "cleaver");
    start_run(&mut b, &remote);
    resolve(&mut b, |b, a| card(b, a, uid).or_else(|| take(b)));
    assert!(installed(&b, uid));
    b.game.trash_by(Corp, muscle).unwrap();
    start_run(&mut b, &remote);
    resolve(&mut b, |b, a| take(b).or_else(|| card(b, a, card_to_pay)));
    assert!(has(&b.game.runner.scored, uid));
    assert!(has(&b.game.runner.discard, card_to_pay));
}
#[test]
fn a_faceup_self_advance_can_discount_another_agenda_and_supply_its_move() {
    let mut b = setup(Corp);
    let uid = install(&mut b, "reboot_project_camb", "new");
    let t = install(&mut b, "reboot_adaptive_netbranes", "new");
    assert!(piece(&b, uid).faceup && !b.game.can_advance_now(piece(&b, uid)));
    b.game.bad_pub = 2;
    for _ in 0..4 {
        b.game.trigger_rezzed_roots(Event::TurnEnded).unwrap();
        settle(&mut b);
    }
    assert_eq!((piece(&b, uid).advancement, b.game.bad_pub), (4, 0));
    let n = b.game.requirement(piece(&b, t));
    assert_eq!(n, piece(&b, t).id.card().advancement.unwrap() - 1);
    edit(&mut b, t).advancement = n;
    act(&mut b, Corp);
    exact(&mut b, Action::Score(t));
    let ice = install(&mut b, "ice_wall", "rd");
    act(&mut b, Runner);
    for use_it in [false, true] {
        start_run(&mut b, "rd");
        resolve(&mut b, |b, a| {
            if use_it {
                return accept(b)
                    .or_else(|| card(b, a, uid))
                    .or_else(|| card(b, a, ice));
            }
            None
        });
        assert_eq!(piece(&b, uid).advancement, if use_it { 3 } else { 4 });
    }
    assert_eq!(piece(&b, ice).advancement, 1);
}
#[test]
fn a_later_score_replaces_the_chosen_server_and_the_toll_spends_a_run_click() {
    let mut b = setup(Corp);
    let uid = score(&mut b, "reboot_project_oskoreia");
    resolve(&mut b, |_, a| mode(a, "hq"));
    assert_eq!(b.game.chosen_servers, [(uid, "hq".to_owned())]);
    score(&mut b, "reboot_smear_campaign");
    resolve(&mut b, |_, a| {
        mode(a, "rd").or_else(|| (a[0]["pickPurpose"] == "order").then_some(0))
    });
    assert_eq!(b.game.bad_pub, 1);
    assert_eq!(b.game.chosen_servers, [(uid, "rd".to_owned())]);
    act(&mut b, Runner);
    b.game.runner.clicks = 2;
    start_run(&mut b, "rd");
    resolve(&mut b, |_, a| mode(a, "click"));
    assert_eq!(b.game.runner.clicks, 1);
    assert_eq!(b.game.runner_state.lost_click_in_run, Some(b.game.serial));
}

#[test]
fn preserving_the_last_click_can_only_lose_the_actual_credit_balance() {
    let mut b = setup(Corp);
    score(&mut b, "reboot_project_oskoreia");
    resolve(&mut b, |_, a| mode(a, "archives"));
    act(&mut b, Runner);
    b.game.runner.clicks = 1;
    b.game.runner.credits = 2;
    start_run(&mut b, "archives");
    resolve(&mut b, |_, a| mode(a, "lose"));
    assert_eq!((b.game.runner.credits, b.game.runner.clicks), (0, 1));
    assert_eq!(b.game.runner_state.lost_click_in_run, None);
}

#[test]
fn naming_opens_the_grip_and_a_discount_cannot_remove_the_additional_install_cost() {
    let mut b = board(Corp);
    let uid = hand(&mut b, "cleaver");
    score(&mut b, "reboot_oddly_specific_horoscope");
    exact(&mut b, Action::Name(id("cleaver").unwrap()));
    resolve(&mut b, |_, _| None);
    let ids = frame(&b, Corp);
    assert_eq!(ids["runner"]["hand"][0]["id"], "cleaver");
    let p = piece(&b, uid);
    let base = p.id.card().cost.unwrap();
    assert_eq!(runner::cost(&b.game, p), base + 3);
    for credits in [2, 3] {
        b.game.runner.credits = credits;
        assert_eq!(
            runner::has_install(
                &b.game,
                trace7_cards::selection::GripInstall::Programs,
                base
            ),
            credits == 3
        );
    }
    b.game.runner.credits = 0;
    runner::install_free(&mut b.game, uid).unwrap();
    settle(&mut b);
    assert!(installed(&b, uid));
    assert_eq!(b.game.runner.credits, 0);
}

#[test]
fn selecting_four_from_archives_keeps_both_chosen_endpoints_around_the_shuffle() {
    let mut b = setup(Corp);
    let four =
        ["hedge_fund", "ice_wall", "enigma", "rototurret"].map(|p| roots::archived(&mut b, p));
    let other = roots::archived(&mut b, "ice_wall");
    score(&mut b, "reboot_uncanny_compulsion");
    resolve(&mut b, |b, a| four.iter().find_map(|uid| card(b, a, *uid)));
    assert!(has(&b.game.corp.discard, other));
    assert!(four.iter().all(|uid| has(&b.game.corp.deck, *uid)));
    assert_eq!(b.game.corp.deck[0].uid, four[2]);
    assert_eq!(b.game.corp.deck.last().unwrap().uid, four[3]);
}

#[test]
fn score_area_retrieval_income_and_precise_trash_filters_use_the_real_zones() {
    let mut b = setup(Corp);
    let source = scored(&mut b, Corp, "reboot_nostalgiologists");
    edit(&mut b, source).agenda = 2;
    let hedge = roots::archived(&mut b, "hedge_fund");
    ability(&mut b, source, 0);
    resolve(&mut b, |b, a| card(b, a, hedge));
    assert_eq!(piece(&b, source).agenda, 1);
    assert!(has(&b.game.corp.hand, hedge));
    live(&mut b, "viktor_1_0", "rd");
    let credits = b.game.corp.credits;
    score(&mut b, "reboot_chronal_retrofitting");
    assert_eq!(b.game.corp.credits, credits + 1);
    let mut b = setup(Corp);
    let hardware = install(&mut b, "dorm_computer", "");
    let virtual_card = install(&mut b, "cookbook", "");
    let other = install(&mut b, "daily_casts", "");
    for hardware_only in [false, true] {
        let effect = claim(&mut b, "reboot_power_grid_reroute", 0);
        exact(&mut b, Action::Answer(hardware_only));
        resolve(&mut b, |_, _| None);
        assert!(has(&b.game.runner.discard, virtual_card));
        assert!(installed(&b, other));
        assert_eq!(installed(&b, hardware), !hardware_only);
        let resolved = b.game.take_scored(Corp, effect).unwrap();
        b.game.corp.discard.push(resolved);
    }
}
#[test]
fn score_area_capacity_and_shared_draw_income_change_only_when_eligible() {
    let mut b = setup(Corp);
    scored(&mut b, Corp, "reboot_communalink_rollout");
    assert_eq!(b.game.hand_limit(Runner), 6);
    b.game.runner.tags = 1;
    assert_eq!(b.game.hand_limit(Corp), 8);
    let source = scored(&mut b, Corp, "reboot_zero_waste_agrefineries");
    let credits = b.game.corp.credits;
    let (hq, grip) = (b.game.corp.hand.len(), b.game.runner.hand.len());
    for pay in [false, true] {
        activate_start(&mut b, source, pay);
        assert_eq!(b.game.corp.hand.len(), hq + usize::from(pay));
        assert_eq!(b.game.runner.hand.len(), grip + usize::from(pay));
    }
    assert_eq!(b.game.corp.credits, credits + 1);
    b.game.draw(Runner, 2).unwrap();
    settle(&mut b);
    assert_eq!(b.game.corp.credits, credits + 1);
}
