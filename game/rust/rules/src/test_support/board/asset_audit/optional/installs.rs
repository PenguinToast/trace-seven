use super::*;

#[test]
fn payments_protect_at_most_the_starting_hq_and_charge_even_an_odd_or_excess_bid() {
    for n in [0, 1, 2, 12] {
        let mut b = table();
        let root = live(&mut b, "alexa_belsky", "new");
        let initial = ids(&b.game.corp.hand);
        let deck = b.game.corp.deck.len();
        b.game.runner.credits = 12;
        act(&mut b, Corp);
        activate(&mut b, root);
        amount(&mut b, root, n);
        let kept = initial.len().min((n / 2) as usize);
        let c = &b.game.corp;
        assert_eq!(b.game.runner.credits, 12 - n);
        assert_eq!(c.hand.len(), kept);
        assert_eq!(c.deck.len(), deck + initial.len() - kept);
        assert!(
            initial
                .iter()
                .all(|&uid| has(&c.hand, uid) || has(&c.deck, uid))
        );
        assert!(has(&c.discard, root));
    }
}

#[test]
fn city_hall_reveals_the_alliance_asset_then_installs_it_in_a_different_remote_for_one_click() {
    let mut b = table();
    let root = live(&mut b, "mumbad_city_hall", "new");
    let target = top(&mut b, "pad_factory");
    top(&mut b, "consulting_visit");
    let other = top(&mut b, "pad_campaign");
    act(&mut b, Corp);
    b.game.corp.clicks = 2;
    activate(&mut b, root);
    assert!(!offered(&b, other));
    select(&mut b, root, target);
    assert!(revealed(&b, target));
    if !installed(&b, target) {
        b.choose(|a| a["server"] == "new" || a["mode"] == "new");
    }
    assert!(installed(&b, target) && !piece(&b, target).rezzed);
    assert_ne!(site(&b, target), site(&b, root));
    assert!(has(&b.game.corp.deck, other));
    assert_eq!(b.game.corp.clicks, 1);
}

#[test]
fn a_hosted_asset_leaving_the_plaza_opens_the_third_slot_again() {
    let mut b = table();
    let root = live(&mut b, "worlds_plaza", "new");
    let assets = [
        "pad_campaign",
        "adonis_campaign",
        "eve_campaign",
        "regolith_mining_license",
    ]
    .map(|p| hand(&mut b, p));
    act(&mut b, Corp);
    b.game.corp.clicks = 4;
    b.game.corp.credits = 10;
    for (i, uid) in assets.into_iter().enumerate() {
        if i == 3 {
            assert_eq!(b.game.corp.clicks, 1);
            assert!(abilities(&b, root).is_empty());
            b.game.trash(assets[0]).unwrap();
            b.game.settle().unwrap();
            b.present();
        }
        activate(&mut b, root);
        select(&mut b, root, uid);
        assert_eq!(piece(&b, uid).host, Some(root));
        assert!(piece(&b, uid).rezzed);
    }
    assert_eq!(
        b.game.installed().filter(|p| p.host == Some(root)).count(),
        3
    );
    assert!(has(&b.game.corp.discard, assets[0]));
}

#[test]
fn levy_reveals_the_requested_ice_and_charges_a_click_and_credit() {
    let mut b = table();
    let root = live(&mut b, "levy_university", "new");
    let target = top(&mut b, "ice_wall");
    act(&mut b, Corp);
    b.game.corp.clicks = 2;
    activate(&mut b, root);
    select(&mut b, root, target);
    assert!(has(&b.game.corp.hand, target));
    assert_eq!((b.game.corp.clicks, b.game.corp.credits), (1, 4));
    assert!(revealed(&b, target));
}

fn install_outer(b: &mut Board, source: Uid, uid: Uid, server: &str) {
    select(b, source, uid);
    b.choose(|a| a["server"] == server || a["mode"] == server);
    if !installed(b, uid) {
        identity::decline(b);
    }
    finish(b);
    assert_eq!(site(b, uid), server);
    assert!(has(&b.game.corp.discard, source));
}

fn trash_to_install_ice(own: bool) {
    let mut b = table();
    let root = live(&mut b, "vaporframe_fabricator", "new");
    let server = if own { site(&b, root) } else { "rd".into() };
    let inner = install(&mut b, "ice_wall", &server);
    let outer = hand(&mut b, if own { "eli_1_0" } else { "ice_wall" });
    b.game.corp.credits = 0;
    attack(&mut b, root);
    during(&mut b, |a| a["access"] == "trash");
    install_outer(&mut b, root, outer, &server);
    assert!(installed(&b, inner));
    assert_eq!(site(&b, inner), server);
    assert_eq!(b.game.corp.credits, 0);
}

#[test]
fn vaporframe_can_install_outer_ice_on_a_central_for_free_when_trashed() {
    trash_to_install_ice(false);
}

#[test]
fn zero_paid_net_damage_from_archives_preserves_grip_and_points() {
    let mut b = table();
    let root = archived(&mut b, "shi_kyu");
    runner(&mut b);
    b.run("archives");
    amount(&mut b, root, 0);
    answer(&mut b, root, true);
    finish(&mut b);
    assert_eq!(
        (
            b.game.corp.credits,
            b.game.runner.hand.len(),
            b.game.runner.points
        ),
        (5, 5, 0)
    );
    assert!(has(&b.game.corp.discard, root));
}

#[test]
fn zero_transferred_advancement_still_pays_the_trash_cost() {
    let mut b = table();
    let root = live(&mut b, "reconstruction_contract", "new");
    edit(&mut b, root).advancement = 2;
    let target = install(&mut b, "offworld_office", "new");
    act(&mut b, Corp);
    activate(&mut b, root);
    if offered(&b, target) {
        select(&mut b, root, target);
    }
    amount(&mut b, root, 0);
    assert_eq!(piece(&b, target).advancement, 0);
    assert!(has(&b.game.corp.discard, root));
}

#[test]
fn zero_withdrawals_cost_the_final_click_but_leave_savings_intact() {
    for print in ["long_term_investment", "sealed_vault"] {
        let mut b = table();
        let root = live(&mut b, print, "new");
        edit(&mut b, root).credits = 8;
        act(&mut b, Corp);
        b.game.corp.clicks = 1;
        ability(&mut b, root, usize::from(print == "sealed_vault"));
        amount(&mut b, root, 0);
        assert_eq!(
            (
                b.game.corp.clicks,
                b.game.corp.credits,
                piece(&b, root).credits
            ),
            (0, 5, 8)
        );
    }
}

#[test]
fn zero_deposit_still_costs_one_and_the_vault_can_be_trashed_for_nothing() {
    let mut b = table();
    let root = live(&mut b, "sealed_vault", "new");
    edit(&mut b, root).credits = 3;
    act(&mut b, Corp);
    b.game.corp.clicks = 2;
    ability(&mut b, root, 0);
    amount(&mut b, root, 0);
    assert_eq!((b.game.corp.credits, piece(&b, root).credits), (4, 3));
    ability(&mut b, root, 2);
    amount(&mut b, root, 0);
    assert!(has(&b.game.corp.discard, root));
    assert_eq!((b.game.corp.credits, b.game.corp.clicks), (4, 2));
}

#[test]
fn recycling_an_operation_and_agenda_awards_one_counter_and_preserves_the_hidden_spare() {
    let mut b = table();
    let root = live(&mut b, "moon_pool", "new");
    let wall = install(&mut b, "ice_wall", "rd");
    let operation = archived(&mut b, "hedge_fund");
    let agenda = archived(&mut b, "hostile_takeover");
    let spare = archived(&mut b, "project_atlas");
    act(&mut b, Corp);
    activate(&mut b, root);
    decline(&mut b, root);
    for uid in [operation, agenda, wall] {
        select(&mut b, root, uid);
    }
    assert_eq!(piece(&b, wall).advancement, 1);
    assert!(has(&b.game.corp.deck, operation) && has(&b.game.corp.deck, agenda));
    assert!(has(&b.game.corp.discard, spare) && !piece(&b, spare).faceup);
}

#[test]
fn vaporframe_can_install_outer_ice_protecting_its_own_server_when_trashed() {
    trash_to_install_ice(true);
}

#[test]
fn assembly_lines_pays_for_outer_ice_and_excludes_agendas_and_all_run_windows() {
    let mut b = table();
    let root = live(&mut b, "advanced_assembly_lines", "new");
    let inner = install(&mut b, "ice_wall", "rd");
    let outer = hand(&mut b, "eli_1_0");
    let agenda = hand(&mut b, "project_atlas");
    let n = b.game.corp.credits;
    act(&mut b, Runner);
    let mut branch = b.reopen();
    explicit(&mut branch, Action::Run("archives".into()));
    pass_without_ability(&mut branch, root);
    act(&mut b, Corp);
    activate(&mut b, root);
    assert!(!offered(&b, agenda));
    install_outer(&mut b, root, outer, "rd");
    assert!(installed(&b, inner));
    assert_eq!(b.game.corp.credits, n - 1);
    assert!(has(&b.game.corp.hand, agenda));
}

#[test]
fn smart_passes_a_zero_value_transfer_which_manual_can_still_activate() {
    for n in [0, 2] {
        let mut b = table();
        let root = live(&mut b, "reconstruction_contract", "new");
        edit(&mut b, root).advancement = n;
        act(&mut b, Runner);
        explicit(&mut b, Action::Run("archives".into()));
        let mut smart = b.reopen();
        smart.present();
        finish(&mut smart);
        assert!(installed(&smart, root));
        for _ in 0..12 {
            if !abilities(&b, root).is_empty() {
                break;
            }
            explicit(&mut b, Action::Continue);
        }
        let warning = if n == 0 {
            "No advancement counters"
        } else {
            "No target"
        };
        let handle = b.game.uid(root);
        assert!(
            b.offers()
                .iter()
                .any(|a| a["card"] == handle && a["playWarningMessage"]["key"] == warning)
        );
        activate(&mut b, root);
        finish(&mut b);
        assert!(has(&b.game.corp.discard, root));
    }
}

#[test]
fn a_paid_transfer_resumes_after_ob_and_can_target_the_newly_installed_card() {
    let mut b = table();
    identity::identity(&mut b, "ob_superheavy_logistics_extract_export_excel");
    let root = live(&mut b, "reconstruction_contract", "new");
    let wall = install(&mut b, "ice_wall", "rd");
    edit(&mut b, root).advancement = 3;
    start(&mut b);
    activate(&mut b, root);
    assert!(has(&b.game.corp.discard, root));
    identity::boolean(&mut b, true);
    let target = b
        .game
        .corp
        .deck
        .iter()
        .find(|p| p.id.name() == "urtica_cipher")
        .unwrap()
        .uid;
    identity::choose(&mut b, target);
    if !installed(&b, target) {
        b.choose(|a| a["server"] == "new" || a["mode"] == "new");
    }
    if b.game.actions().contains(&Action::Answer(true)) {
        identity::boolean(&mut b, true);
    }
    assert!(installed(&b, target) && piece(&b, target).rezzed);
    identity::choose(&mut b, target);
    identity::amount(&mut b, 2);
    assert_eq!(piece(&b, target).advancement, 2);
    assert_eq!(piece(&b, wall).advancement, 0);
    assert_eq!(
        b.game
            .corp
            .discard
            .iter()
            .filter(|p| p.id.name() == "reconstruction_contract")
            .count(),
        1
    );
}
