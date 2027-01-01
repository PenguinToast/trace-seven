//! Historical Kitara cases use the same save-aware action and access driver.
use super::*;

fn turn(side: Side) -> Board {
    let mut b = fixture(side);
    b.game.runner.clicks = 4;
    deck(&mut b, "sure_gamble", 12);
    deck(&mut b, "hedge_fund", 12);
    b
}

pub(super) fn fire(b: &mut Board, uid: Uid, event: Event, picks: &[Want<'_>]) {
    b.game.trigger(uid, event).unwrap();
    settle(b);
    complete(b, picks);
}

fn reach_ability(b: &mut Board, uid: Uid) {
    until(b, &[], |b| offered(b, uid).is_some());
    take(b, uid);
}

fn meet(b: &mut Board, server: &str) {
    complete(b, &[]);
    b.run(server);
    until(b, &[], |b| {
        b.game
            .run
            .as_ref()
            .is_some_and(|r| r.phase == run::Window::EncounterIce)
    });
}

// Kitara:21
#[test]
fn mixed_first_and_last_breaks_after_a_dynamic_prefix_count_for_hippo() {
    let mut b = turn(Runner);
    let hippo = put(&mut b, "hippo");
    let last = put(&mut b, "gbahali");
    let first = put(&mut b, "kongamato");
    put(&mut b, "cyberdelia");
    let warden = live(&mut b, "warden_fatuma", "new");
    let ice = live(&mut b, "eli_1_0", "rd");
    meet(&mut b, "rd");
    let rows = &b.game.run.as_ref().unwrap().subs;
    assert_eq!(rows.len(), 3);
    assert!(rows[0].granted);
    b.game.trash_corp_cost(warden).unwrap();
    settle(&mut b);
    assert_eq!(b.game.run.as_ref().unwrap().subs.len(), 2);
    let n = b.game.runner.credits;
    reach_ability(&mut b, last);
    until(&mut b, &[], |b| offered(b, first).is_some());
    assert_eq!(
        b.game
            .run
            .as_ref()
            .unwrap()
            .subs
            .iter()
            .map(|s| s.broken)
            .collect::<Vec<_>>(),
        [false, true]
    );
    take(&mut b, first);
    complete(&mut b, &[Card(hippo), Answer(true), Branch(true)]);
    assert!(has(&b.game.corp.discard, ice));
    assert!(has(&b.game.runner.removed, hippo));
    assert_eq!(b.game.runner.credits, n + 1);
}

// Kitara:50
#[test]
fn takobi_powers_a_non_ai_breaker_and_logic_bomb_bypasses_for_all_clicks() {
    let mut b = turn(Runner);
    let takobi = put(&mut b, "takobi");
    let decoder = put(&mut b, "gordian_blade");
    let bomb = put(&mut b, "logic_bomb");
    live(&mut b, "enigma", "rd");
    edit(&mut b, takobi).power = 2;
    meet(&mut b, "rd");
    let base = strength(&b, decoder);
    assert_eq!(b.game.runner.clicks, 3);
    reach_ability(&mut b, takobi);
    until(&mut b, &[Card(decoder)], |b| offered(b, bomb).is_some());
    assert_eq!(strength(&b, decoder), base + 3);
    assert_eq!(piece(&b, takobi).power, 0);
    take(&mut b, bomb);
    assert!(
        b.game
            .activity()
            .events
            .iter()
            .any(|e| matches!(e.fact, Occurrence::Bypassed { .. }))
    );
    assert_eq!(b.game.runner.clicks, 0);
}

// Kitara:67
#[test]
fn transfer_and_install_viruses_contribute_to_one_purge_and_one_payout() {
    let mut b = turn(Runner);
    let plague = put(&mut b, "plague");
    let consume = put(&mut b, "consume");
    let chip = put(&mut b, "friday_chip");
    let acacia = put(&mut b, "acacia");
    let knob = put(&mut b, "knobkierie");
    cast(&mut b, "contaminate", &[Card(chip)]);
    fire(
        &mut b,
        chip,
        Event::TurnStarted,
        &[Card(consume), Branch(true)],
    );
    fire(
        &mut b,
        knob,
        Event::FirstSuccessfulRun,
        &[Card(consume), Branch(true)],
    );
    fire(&mut b, plague, Event::SuccessfulRun, &[Branch(true)]);
    assert_eq!((piece(&b, plague).virus, piece(&b, consume).virus), (2, 2));
    let (credits, count) = (b.game.runner.credits, b.game.runner.deck.len());
    action(&mut b, Corp);
    cast(&mut b, "reverse_infection", &[Branch(true), Answer(true)]);
    assert_eq!(b.game.runner.credits, credits + 6);
    assert!(has(&b.game.runner.discard, acacia));
    assert_eq!(b.game.runner.deck.len(), count - 2);
}

// Kitara:89
#[test]
fn calibration_and_vault_spend_themselves_and_two_advancements_to_stop_a_run() {
    let mut b = turn(Corp);
    let vault = live(&mut b, "bio_vault", "new");
    let server = site(&b, vault);
    let calibration = live(&mut b, "calibration_testing", &server);
    edit(&mut b, vault).advancement = 1;
    complete(&mut b, &[]);
    action(&mut b, Corp);
    ability(&mut b, calibration);
    complete(&mut b, &[Card(vault)]);
    assert_eq!(piece(&b, vault).advancement, 2);
    action(&mut b, Runner);
    b.run(&server);
    reach_ability(&mut b, vault);
    complete(&mut b, &[]);
    assert!(has(&b.game.corp.discard, vault));
    assert!(b.game.run.is_none() && !successful(&b, &server));
}

// Kitara:103
#[test]
fn cashing_out_and_expiring_assets_pay_and_damage_after_trash() {
    let mut b = turn(Corp);
    let front = live(&mut b, "ngo_front", "new");
    let rashida = live(&mut b, "rashida_jaheem", "new");
    let urban = live(&mut b, "urban_renewal", "new");
    edit(&mut b, front).advancement = 2;
    grip(&mut b, "sure_gamble", 5);
    complete(&mut b, &[]);
    action(&mut b, Corp);
    let (credits, cards) = (b.game.corp.credits, b.game.corp.deck.len());
    let from = b
        .game
        .actions()
        .into_iter()
        .filter(|a| matches!(a,Action::Ability{uid,..}if *uid==front))
        .nth(1)
        .unwrap();
    exact(&mut b, from);
    complete(&mut b, &[]);
    fire(
        &mut b,
        rashida,
        Event::TurnStarted,
        &[Branch(true), Answer(true)],
    );
    assert_eq!(b.game.corp.credits, credits + 11);
    assert_eq!(b.game.corp.deck.len(), cards - 3);
    let n = b.game.runner.hand.len();
    for _ in 0..3 {
        fire(&mut b, urban, Event::TurnStarted, &[]);
    }
    assert_eq!(b.game.runner.hand.len(), n - 4);
    assert!(has(&b.game.corp.discard, urban));
}

// Kitara:122
#[test]
fn lewi_changes_the_hand_limit_only_while_active_and_portal_sees_the_new_grip() {
    let mut b = turn(Runner);
    let lewi = put(&mut b, "lewi_guilherme");
    let zero = put(&mut b, "zer0");
    let portal = live(&mut b, "personalized_portal", "new");
    grip(&mut b, "sure_gamble", 5);
    assert_eq!(b.game.hand_limit(Corp), 4);
    fire(
        &mut b,
        lewi,
        Event::TurnStarted,
        &[Branch(false), Answer(false)],
    );
    assert_eq!(b.game.hand_limit(Corp), 5);
    let (cards, credits) = (b.game.runner.hand.len(), b.game.corp.credits);
    ability(&mut b, zero);
    complete(&mut b, &[]);
    fire(&mut b, portal, Event::TurnStarted, &[Branch(true)]);
    assert_eq!(b.game.runner.hand.len(), cards + 2);
    assert_eq!(b.game.corp.credits, credits + ((cards + 2) / 2) as i16);
}

// Kitara:140
#[test]
fn retaliation_offers_the_runner_counterplay_and_removes_the_operation() {
    let mut b = turn(Corp);
    b.game.corp.credits = 35;
    b.game.corp.clicks = 5;
    let item = put(&mut b, "zamba");
    let first = put(&mut b, "gordian_blade");
    let second = put(&mut b, "corroder");
    let wake = hand(&mut b, "wake_up_call");
    assert!(!playable(&b, wake));
    b.game.last_runner.trashed_corp = true;
    play(&mut b, wake);
    complete(&mut b, &[Card(item), Branch(true), Answer(true)]);
    assert!(has(&b.game.corp.removed, wake));
    assert!(has(&b.game.runner.discard, item));
    cast(
        &mut b,
        "threat_assessment",
        &[Card(second), Branch(true), Answer(true)],
    );
    assert_eq!(b.game.runner.tags, 2);
    cast(&mut b, "self_growth_program", &[]);
    assert!(has(&b.game.runner.hand, first) && has(&b.game.runner.hand, second));
    cast(&mut b, "riot_suppression", &[Branch(false), Answer(false)]);
    assert_eq!(b.game.next_clicks, -3);
}

pub(super) fn effect(b: &mut Board, name: &str, picks: &[Want<'_>]) {
    let card = copy(b, name);
    b.game.play_card(card).unwrap();
    settle(b);
    complete(b, picks);
}

// Kitara:162
#[test]
fn intake_reacts_outside_archives_and_procedure_counts_matching_cards_including_the_returned_one() {
    use crate::corp_extra::orders::Choice as CorpChoice;
    let mut b = turn(Runner);
    let breaker = put(&mut b, "corroder");
    let intake = hand(&mut b, "intake");
    breach(
        &mut b,
        Central::Hq,
        &[Card(breaker), Branch(true), Answer(true)],
    );
    assert!(has(&b.game.runner.hand, breaker));
    assert!(has(&b.game.corp.hand, intake));
    let p = b.game.detach(intake).unwrap();
    b.game.corp.discard.push(p);
    let other = put(&mut b, "gordian_blade");
    breach(
        &mut b,
        Central::Archives,
        &[Card(other), Branch(true), Answer(true)],
    );
    assert!(installed(&b, other));
    let credits = b.game.corp.credits;
    action(&mut b, Corp);
    let card = copy(&mut b, "standard_procedure");
    b.game.play_card(card).unwrap();
    settle(&mut b);
    exact(
        &mut b,
        Action::CorpChoice(CorpChoice::Type(crate::Kind::Program)),
    );
    complete(&mut b, &[]);
    assert_eq!(b.game.corp.credits, credits + 2);
}

// Kitara:177
#[test]
fn genotyping_recycles_fresh_mills_and_distract_can_resume_its_hand_choice() {
    let mut b = turn(Corp);
    b.game.corp.credits = 40;
    b.game.corp.clicks = 4;
    let top = top(&mut b, "enigma");
    cast(&mut b, "genotyping", &[Card(top), Branch(false)]);
    assert!(has(&b.game.corp.deck, top));
    let x = hand(&mut b, "hedge_fund");
    exact(&mut b, Action::Credit);
    let m = launch(&mut b, "distract_the_masses");
    assert!(offered(&b, x).is_some());
    complete(&mut b, &[Card(x), Branch(false)]);
    assert!(has(&b.game.corp.removed, m));
}

// Kitara:199
#[test]
fn interrupted_acacia_retains_the_actual_purge_count_for_reverse_infection() {
    let mut b = turn(Corp);
    let acacia = put(&mut b, "acacia");
    let consume = put(&mut b, "consume");
    edit(&mut b, consume).virus = 7;
    let n = b.game.runner.deck.len();
    exact(&mut b, Action::Credit);
    launch(&mut b, "reverse_infection");
    exact(&mut b, Action::Answer(true));
    assert_eq!(b.game.side, Runner);
    complete(&mut b, &[Branch(true), Answer(true)]);
    assert_eq!(b.game.runner.deck.len(), n - 2);
    assert!(has(&b.game.runner.discard, acacia));
}

// Kitara:217
#[test]
fn asa_and_419_share_the_first_install_and_jinja_redirects_a_drawn_ice_to_the_grid() {
    let mut b = turn(Corp);
    identity(&mut b, "asa_group_security_through_vigilance");
    identity(&mut b, "419_amoral_scammer");
    let eli = hand(&mut b, "eli_1_0");
    let pad = install(&mut b, "pad_campaign", "new");
    complete(&mut b, &[Card(eli), Branch(true), Answer(true)]);
    assert_eq!(site(&b, eli), site(&b, pad));
    assert_eq!(b.game.corp.credits, 19);
    let grid = live(&mut b, "jinja_city_grid", "rd");
    let enigma = top(&mut b, "enigma");
    b.game.draw_into_hand(Corp, 1).unwrap();
    settle(&mut b);
    complete(&mut b, &[Card(enigma), Branch(true), Answer(true)]);
    assert_eq!(site(&b, enigma), site(&b, grid));
    let later = hand(&mut b, "ice_wall");
    install(&mut b, "pad_campaign", "new");
    complete(&mut b, &[Card(later), Branch(true), Answer(true)]);
    assert!(has(&b.game.corp.hand, later));
}

// Kitara:235
#[test]
fn reconstruction_contract_redirects_meat_advancement_and_sso_counts_faceup_points() {
    let mut b = turn(Corp);
    let p = live(&mut b, "reconstruction_contract", "new");
    let agenda = install(&mut b, "offworld_office", "new");
    let ice = live(&mut b, "eli_1_0", "rd");
    hand(&mut b, "sure_gamble");
    b.game.damage_from(p, 1, Damage::Meat).unwrap();
    settle(&mut b);
    complete(&mut b, &[Branch(true), Answer(true)]);
    action(&mut b, Corp);
    assert_eq!(piece(&b, p).advancement, 1);
    ability(&mut b, p);
    complete(&mut b, &[Card(agenda), Number(1)]);
    assert_eq!(piece(&b, agenda).advancement, 1);
    edit(&mut b, agenda).faceup = true;
    let id = identity(&mut b, "sso_industries_fueling_innovation");
    fire(&mut b, id, Event::DiscardEnded, &[Card(ice)]);
    assert_eq!(
        piece(&b, ice).advancement,
        piece(&b, agenda).id.card().points.unwrap()
    );
}

// Kitara:251
#[test]
fn kiting_can_resume_at_a_discounted_install_and_reclaim_can_retrieve_its_own_cost() {
    let mut b = turn(Runner);
    b.game.this_turn.successful.push("rd".into());
    let program = hand(&mut b, "gordian_blade");
    exact(&mut b, Action::Credit);
    cast(&mut b, "credit_kiting", &[Card(program)]);
    assert!(installed(&b, program));
    assert_eq!(b.game.runner.tags, 1);
    let reclaim = put(&mut b, "reclaim");
    let breaker = hand(&mut b, "corroder");
    b.game.runner.clicks = 4;
    b.game.runner.credits = 20;
    ability(&mut b, reclaim);
    complete(&mut b, &[Card(breaker)]);
    assert!(installed(&b, breaker));
    assert!(has(&b.game.runner.discard, reclaim));
}

// Kitara:272
#[test]
fn crypt_installs_a_virus_and_creativity_uses_the_full_printed_program_cost() {
    let mut b = turn(Runner);
    b.game.runner.credits = 30;
    let crypt = put(&mut b, "crypt");
    let consume = top(&mut b, "consume");
    edit(&mut b, crypt).virus = 3;
    ability(&mut b, crypt);
    complete(&mut b, &[Card(consume), Print("consume"), Branch(true)]);
    assert!(installed(&b, consume));
    let gordian = hand(&mut b, "gordian_blade");
    let fracter = top(&mut b, "corroder");
    let credits = b.game.runner.credits;
    effect(
        &mut b,
        "emergent_creativity",
        &[
            Card(fracter),
            Print("corroder"),
            Card(gordian),
            Branch(false),
        ],
    );
    assert!(installed(&b, fracter));
    assert_eq!(b.game.runner.credits, credits);
}

// Kitara:290
#[test]
fn by_any_means_trashes_the_accessed_agenda_and_inflicts_meat_damage_instead_of_a_steal() {
    let mut b = turn(Runner);
    let agenda = top(&mut b, "offworld_office");
    cast(&mut b, "by_any_means", &[]);
    grip(&mut b, "sure_gamble", 3);
    b.run("rd");
    complete(&mut b, &[Access("steal")]);
    assert!(has(&b.game.corp.discard, agenda));
    assert_eq!(b.game.runner.hand.len(), 2);
    assert_eq!(b.game.runner.points, 0);
}
mod decisions;
mod results;
mod runs;
