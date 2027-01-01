//! Vantage Point interactions with scoring, replacement and access.
use super::*;

// Vantage:19
#[test]
fn selecting_facedown_agendas_is_not_turning_archives_faceup() {
    ruling!(nurse_hanh);
    let mut b = fixture(Corp);
    let pool = live(&mut b, "moon_pool", "new");
    put(&mut b, "nurse_hanh");
    deck(&mut b, "cleaver", 4);
    for _ in 0..2 {
        archived(&mut b, "offworld_office");
    }
    ability(&mut b, pool);
    complete(&mut b, &[Print("offworld_office")]);
    assert_eq!(b.game.corp.deck.len(), 2);
    assert!(b.game.runner.hand.is_empty());
    for _ in 0..2 {
        archived(&mut b, "hedge_fund");
    }
    breach(&mut b, Central::Archives, &[]);
    assert_eq!(b.game.runner.hand.len(), 2);
}

// Vantage:32
#[test]
fn replacement_covers_the_added_row_and_the_printed_stop() {
    ruling!(stick_and_poke);
    let mut b = fixture(Runner);
    put(&mut b, "stick_and_poke");
    put(&mut b, "tsakhia_bankhar_gantulga");
    live(&mut b, "palisade", "hq");
    grip(&mut b, "sure_gamble", 2);
    top(&mut b, "cleaver");
    start(&mut b);
    complete(&mut b, &[Site("hq")]);
    b.run("hq");
    complete(&mut b, &[]);
    assert!(b.game.runner.hand.is_empty());
    assert_eq!(b.game.runner.deck.len(), 1);
    assert_eq!(b.game.this_turn.successful.servers(), ["hq"]);
}

// Vantage:65
#[test]
fn redirect_limits_the_derez_to_archives_without_cancelling_the_follow_up() {
    ruling!(kompromat_redirect);
    for print in ["kompromat", "aircheck"] {
        let mut b = fixture(Runner);
        let root = live(&mut b, "nico_campaign", "new");
        let original = live(&mut b, "palisade", "rd");
        let final_ice = live(&mut b, "engram_flush", "archives");
        let agenda = redirect(&mut b);
        launch(&mut b, print);
        until(
            &mut b,
            &[
                Card(agenda),
                Site("rd"),
                Card(final_ice),
                Site("remote1"),
                Answer(true),
            ],
            |b| {
                if offered(b, final_ice).is_some() {
                    assert!(offered(b, original).is_none())
                }
                done(b)
            },
        );
        assert!(successful(&b, "archives"));
        assert!(piece(&b, original).rezzed);
        if print == "kompromat" {
            assert!(!piece(&b, final_ice).rezzed);
            assert_eq!(b.game.bad_pub, 0);
        } else {
            assert!(b.game.this_turn.ran.servers().contains(&site(&b, root)));
        }
    }
}

// Vantage:89
#[test]
fn installing_underdome_after_the_rez_still_draws_before_discard() {
    ruling!(underdome_irregulars);
    let mut b = fixture(Runner);
    let ice = install(&mut b, "palisade", "hq");
    grip(&mut b, "sure_gamble", 5);
    deck(&mut b, "cleaver", 2);
    deck(&mut b, "hedge_fund", 2);
    b.game.rez(ice, 0).unwrap();
    settle(&mut b);
    put(&mut b, "underdome_irregulars");
    b.game.runner.clicks = 0;
    exact(&mut b, Action::EndTurn);
    complete(&mut b, &[Answer(true)]);
    assert_eq!(b.game.runner.hand.len(), 5);
    assert_eq!(b.game.runner.discard.len(), 2);
}

// Vantage:105
#[test]
fn scored_penalties_are_independent_and_do_not_replace_a_new_installed_copy() {
    ruling!(word_on_the_street_copies);
    let mut b = fixture(Corp);
    for _ in 0..2 {
        let penalty = put(&mut b, "word_on_the_street");
        let prize = agenda(&mut b, "offworld_office", "new");
        exact(&mut b, Action::Score(prize));
        complete(&mut b, &[]);
        assert!(has(&b.game.corp.scored, penalty));
        assert!(!piece(&b, penalty).forfeitable());
    }
    let active = put(&mut b, "word_on_the_street");
    assert!(installed(&b, active));
    assert_eq!(
        b.game
            .corp
            .scored
            .iter()
            .filter(|p| p.id == piece(&b, active).id)
            .count(),
        2
    );
    assert_eq!(b.game.corp.points, 2);
}

// Vantage:120
#[test]
fn a_resource_installed_during_the_score_cost_can_react_only_to_an_older_agenda() {
    ruling!(word_on_the_street_baz);
    ruling!(ob_word_on_the_street);
    for older in [false, true] {
        let mut b = fixture(Corp);
        identity(&mut b, "ob_superheavy_logistics_extract_export_excel");
        identity(&mut b, "barry_baz_wong_tri_maf_veteran");
        let bank = live(&mut b, "nico_campaign", "new");
        let prize = agenda(&mut b, "azef_protocol", "new");
        if older {
            edit(&mut b, prize).installed -= 1;
        }
        let ice = top(&mut b, "tithe");
        let resource = hand(&mut b, "word_on_the_street");
        grip(&mut b, "sure_gamble", 3);
        top(&mut b, "cleaver");
        exact(&mut b, Action::Score(prize));
        complete(
            &mut b,
            &[Card(bank), Card(ice), Card(resource), Answer(true)],
        );
        assert!(has(&b.game.corp.discard, bank));
        assert!(piece(&b, ice).rezzed);
        assert!(has(&b.game.corp.scored, prize));
        assert_eq!(
            has(&b.game.runner.discard, resource),
            older,
            "{} {:?} {:?} {:?}",
            older,
            b.game.runner.hand,
            b.game.rig,
            b.game.corp.scored
        );
        assert_eq!(installed(&b, resource), !older);
        assert_eq!(b.game.runner.credits, if older { 22 } else { 18 });
        assert_eq!(b.game.runner.hand.len(), if older { 2 } else { 1 });
    }
}

// Vantage:142
#[test]
fn maintenance_redirect_uses_the_hq_campus() {
    ruling!(maintenance_access_melies);
    let mut b = fixture(Runner);
    let campus = identity(&mut b, "melies_u_only_the_brightest");
    b.game.secret_server = Some(Central::Hq);
    let card = top(&mut b, "hedge_fund");
    cast(&mut b, "maintenance_access", &[Mode("draw"), Answer(true)]);
    assert!(has(&b.game.corp.hand, card));
    assert_eq!(piece(&b, campus).face, 1);
}

// Vantage:159
#[test]
fn the_tag_cost_can_install_a_new_rez_target_but_never_retargets_a_rezzed_copy() {
    ruling!(unleash);
    let mut b = fixture(Corp);
    identity(&mut b, "synapse_global_faster_than_thought");
    b.game.runner.tags = 1;
    let old = live(&mut b, "palisade", "hq");
    let ice = hand(&mut b, "tithe");
    install(&mut b, "palisade", "rd");
    launch(&mut b, "unleash");
    until(&mut b, &[Card(ice), Answer(true)], |b| {
        installed(b, ice) && offered(b, ice).is_some()
    });
    assert!(offered(&b, old).is_none());
    take(&mut b, ice);
    exact(
        &mut b,
        Action::CorpChoice(crate::corp_extra::orders::Choice::Subroutine(1)),
    );
    complete(&mut b, &[]);
    assert!(piece(&b, ice).rezzed);
    assert_eq!(b.game.corp.credits, 21);
}

// Vantage:178
#[test]
fn the_runner_can_choose_partial_bad_publicity_removal() {
    ruling!(scapegoat);
    let mut b = fixture(Corp);
    let breaker = put(&mut b, "cleaver");
    b.game.bad_pub = 1;
    launch(&mut b, "scapegoat");
    assert_eq!(b.game.side, Runner);
    b.choose_index(0, None);
    complete(&mut b, &[]);
    assert_eq!(b.game.bad_pub, 0);
    assert!(installed(&b, breaker));
}

pub(super) fn finish_central(b: &mut Board, choices: &[Want<'_>], server: &str) -> usize {
    let mut seen = 0;
    until(b, choices, |b| {
        let pile = if server == "hq" {
            &b.game.corp.hand
        } else {
            &b.game.corp.deck
        };
        seen+=b.game.activity().events.iter().filter(|e|matches!(&e.fact,Occurrence::Accessed{card,from,..}if from==server && has(pile,card.uid))).count();
        done(b)
    });
    seen
}

// Vantage:189
#[test]
fn flagship_at_the_destination_blocks_success_and_the_extra_access() {
    ruling!(flagship_baker);
    let mut b = fixture(Runner);
    let breaker = put(&mut b, "baker");
    put(&mut b, "penumbral_toolkit");
    put(&mut b, "docklands_pass");
    live(&mut b, "flagship", "hq");
    grip(&mut b, "hedge_fund", 3);
    ability(&mut b, breaker);
    let n = finish_central(&mut b, &[Mode("hq")], "hq");
    assert!(b.game.this_turn.breached.iter().any(|s| s == "hq"));
    assert!(b.game.this_turn.successful.is_empty());
    assert_eq!(n, 1);
}

// Vantage:205
#[test]
fn flagship_outside_the_attacked_server_does_not_limit_eru() {
    ruling!(flagship_archives);
    let mut b = fixture(Runner);
    let source = put(&mut b, "eru_ayase_pessoa");
    live(&mut b, "flagship", "rd");
    deck(&mut b, "hedge_fund", 3);
    scored(&mut b, "send_a_message", Runner);
    ability(&mut b, source);
    let n = finish_central(&mut b, &[], "rd");
    assert!(successful(&b, "archives"));
    assert_eq!(n, 2);
}

// Vantage:237
#[test]
fn bad_publicity_cannot_pay_the_toll_to_declare_the_run() {
    ruling!(cold_site_server);
    for print in ["cold_site_server", "reduced_service"] {
        let mut b = fixture(Runner);
        let source = live(&mut b, print, "hq");
        complete(&mut b, &[]);
        edit(&mut b, source).power = 1;
        b.game.bad_pub = 5;
        b.game.runner.credits = 0;
        let offered = |b: &Board| b.game.actions().contains(&Action::Run("hq".into()));
        assert!(!offered(&b), "{print}");
        assert!(b.game.this_turn.ran.is_empty());
        b.game.runner.credits = (1..=10)
            .find(|n| {
                b.game.runner.credits = *n;
                offered(&b)
            })
            .unwrap();
        b.run("hq");
        complete(&mut b, &[]);
        assert_eq!(b.game.this_turn.ran.servers(), ["hq"]);
        assert_eq!(b.game.runner.credits, 0);
    }
}

// Vantage:252
#[test]
fn the_transfer_amount_is_frozen_before_the_tag_gives_the_corp_income() {
    ruling!(transfer_of_wealth);
    let mut b = fixture(Runner);
    identity(&mut b, "nbn_reality_plus");
    b.game.corp.credits = 1;
    cast(&mut b, "transfer_of_wealth", &[Mode("gain")]);
    assert_eq!(
        (
            b.game.corp.credits,
            b.game.runner.credits,
            b.game.runner.tags
        ),
        (2, 22, 1)
    );
}

// Vantage:45
#[test]
fn kompromat_uses_the_defense_at_declaration_and_success_before_a_remote_disappears() {
    ruling!(kompromat_initial_ice);
    for mode in ["central", "early", "late"] {
        let mut b = fixture(Runner);
        let ice = install(
            &mut b,
            "palisade",
            if mode == "central" { "hq" } else { "new" },
        );
        let server = site(&b, ice);
        let root = (mode == "late").then(|| install(&mut b, "nico_campaign", &server));
        launch(&mut b, "kompromat");
        until(&mut b, &[Site(&server)], |b| b.game.run.is_some());
        b.game.trash(ice).unwrap();
        settle(&mut b);
        if let Some(root) = root {
            until(&mut b, &[], |b| successful(b, &server));
            b.game.trash(root).unwrap();
            settle(&mut b);
        }
        complete(&mut b, &[]);
        assert_eq!(b.game.bad_pub, u8::from(mode != "early"), "{mode}");
    }
}

// Vantage:219
#[test]
fn a_late_access_limit_includes_the_current_card_and_exempts_its_source() {
    ruling!(flagship_mid_breach);
    let mut b = fixture(Runner);
    let grid = install(&mut b, "flagship", "rd");
    deck(&mut b, "hedge_fund", 5);
    b.game.turn_effects.central_extra_access = 3;
    complete(&mut b, &[]);
    b.run("rd");
    until(&mut b, &[Want::AccessSource("rd")], |b| {
        b.game
            .accessed_card()
            .is_some_and(|uid| has(&b.game.corp.deck, uid))
    });
    b.game.rez(grid, 0).unwrap();
    settle(&mut b);
    complete(&mut b, &[]);
    assert!(piece(&b, grid).rezzed);
    assert_eq!(b.accesses.len(), 2);
    assert!(successful(&b, "rd"));
}

// Vantage:261
#[test]
fn after_a_pool_paid_trash_the_departed_grid_no_longer_punishes_hosted_payment() {
    ruling!(shackleton_hosted_credits);
    let mut b = fixture(Runner);
    let grid = live(&mut b, "shackleton_grid", "new");
    let server = site(&b, grid);
    let asset = live(&mut b, "nico_campaign", &server);
    let toolkit = put(&mut b, "penumbral_toolkit");
    let grid_price = piece(&b, grid).id.card().trash.unwrap();
    let asset_price = piece(&b, asset).id.card().trash.unwrap();
    b.game.manual_funding[1] = true;
    b.run(&server);
    for _ in 0..80 {
        if done(&b) {
            break;
        }
        let menu = b.game.actions();
        if let Some(i) = menu.iter().position(|a| matches!(a, Action::Funding(_))) {
            let last = menu
                .iter()
                .rposition(|a| matches!(a, Action::Funding(_)))
                .unwrap();
            let index = if installed(&b, grid) { last } else { i };
            b.choose_index(index, None);
        } else {
            assert!(
                !menu.contains(&Action::Answer(true)),
                "unexpected damage offer"
            );
            step(&mut b, &[Card(grid), Access("trash")]);
        }
    }
    assert!(has(&b.game.corp.discard, grid) && has(&b.game.corp.discard, asset));
    assert_eq!(b.game.runner.credits, 20 - grid_price);
    assert_eq!(piece(&b, toolkit).credits, (4 - asset_price).max(0));
}
