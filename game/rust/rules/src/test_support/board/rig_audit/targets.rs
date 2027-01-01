use super::*;
use crate::priority::{self, Decision, Mode};

// auditRigTargets:75
#[test]
fn three_hosted_events_allow_peddler_trash_without_a_smart_stop() {
    let mut b = table();
    for _ in 0..3 {
        top(&mut b, "sure_gamble");
    }
    let p = rig(&mut b, "street_peddler");
    b.game.active = Corp;
    b.game.phase = Phase::Response;
    let menu = b.game.actions();
    assert_eq!(
        priority::policy(&b.game, &menu, Mode::Able, false),
        Decision::Stop
    );
    assert!(matches!(
        priority::policy(&b.game, &menu, Mode::Smart, false),
        Decision::Pass(_)
    ));
    ability(&mut b, p);
    assert_eq!(b.game.runner.discard.len(), 4);
    assert!(has(&b.game.runner.discard, p));
    assert_eq!(b.game.runner.clicks, 4);
}

// auditRigTargets:89
#[test]
fn reclaim_installs_hardware_or_a_virtual_resource_at_full_price() {
    for name in ["the_twinning", "plascrete_carapace"] {
        let mut b = table();
        let p = rig(&mut b, "reclaim");
        let paid = hand(&mut b, "corroder");
        let target = discard(&mut b, name);
        ability(&mut b, p);
        if has(&b.game.runner.hand, paid) {
            take(&mut b, paid);
        }
        take(&mut b, target);
        finish(&mut b);
        assert!(has(&b.game.runner.discard, paid));
        assert!(installed(&b, target));
        assert_eq!(b.game.runner.credits, 27);
    }
}

// auditRigTargets:100
#[test]
fn peddler_installs_a_resource_or_program_at_one_credit_less_and_trashes_the_hardware() {
    for name in ["daily_casts", "corroder"] {
        let mut b = table();
        let target = top(&mut b, name);
        let spare = top(&mut b, "plascrete_carapace");
        let p = rig(&mut b, "street_peddler");
        ability(&mut b, p);
        take(&mut b, target);
        finish(&mut b);
        assert!(has(&b.game.runner.discard, spare));
        assert!(installed(&b, target));
        assert_eq!(
            b.game.runner.credits,
            31 - piece(&b, target).id.card().cost.unwrap()
        );
    }
}

// auditRigTargets:111
#[test]
fn artist_and_cafe_select_the_hardware_instead_of_the_program() {
    for name in ["the_artist", "paules_cafe"] {
        let mut b = table();
        let p = rig(&mut b, name);
        rig(&mut b, "mr_li");
        let target = hand(&mut b, "plascrete_carapace");
        let program = hand(&mut b, "corroder");
        if name == "paules_cafe" {
            ability(&mut b, p);
            take(&mut b, target);
            finish(&mut b);
            assert_eq!(piece(&b, target).host, Some(p));
        }
        exact(&mut b, Action::Ability { uid: p, index: 1 });
        if !installed(&b, target) {
            take(&mut b, target);
        }
        finish(&mut b);
        assert!(installed(&b, target));
        assert_eq!(piece(&b, target).power, 4);
        assert!(has(&b.game.runner.hand, program));
        assert_eq!(
            b.game.runner.credits,
            if name == "paules_cafe" { 27 } else { 28 }
        );
    }
}

// auditRigTargets:139
#[test]
fn turning_one_facedown_card_up_leaves_the_other_untouched_and_does_not_reinstall_it() {
    for trash in [true, false] {
        let mut b = table();
        let p = rig(&mut b, "assimilator");
        let event = hand(&mut b, "sure_gamble");
        let hardware = hand(&mut b, "plascrete_carapace");
        for uid in [event, hardware] {
            b.game.install_facedown(uid).unwrap();
        }
        settle(&mut b);
        ability(&mut b, p);
        take(&mut b, if trash { event } else { hardware });
        finish(&mut b);
        assert_eq!(installed(&b, event), !trash);
        assert_eq!(has(&b.game.runner.discard, event), trash);
        assert_eq!(piece(&b, hardware).faceup, !trash);
        assert!(installed(&b, hardware));
        assert_eq!(piece(&b, hardware).power, 0);
        assert_eq!((b.game.runner.credits, b.game.runner.clicks), (30, 2));
    }
}

// auditRigTargets:154
#[test]
fn peddler_leftovers_stay_private_during_selection_and_the_next_install_trigger() {
    let mut b = Board::start(crate::test_support::rig::starter(), "rules".into());
    super::super::identity::install(&mut b, "paige_piper", "");
    top(&mut b, "sure_gamble");
    let selected = top(&mut b, "aniccam");
    top(&mut b, "corroder");
    let p = hand(&mut b, "street_peddler");
    runner::install_free(&mut b.game, p).unwrap();
    settle(&mut b);
    order_listeners(&mut b);
    if chooser(&b).is_some() {
        decline(&mut b);
    }
    b.kind("keep");
    b.kind("keep");
    through(&mut b, |b| {
        b.game
            .actions()
            .iter()
            .any(|a| matches!(a,Action::Ability{uid,..} if *uid==p))
    });
    ability(&mut b, p);
    let mut b = b.reopen();
    assert!(b.offers().iter().any(|a| a["id"] == "aniccam"));
    take(&mut b, selected);
    let mut b = b.reopen();
    assert_eq!(b.game.runner.discard.len(), 1);
    let frame = crate::view::view(&b.game, Corp, &b.game.actions());
    assert!(
        frame["runner"]["other"]
            .as_array()
            .unwrap()
            .iter()
            .all(|p| p.get("id").is_none())
    );
    let before = b.game.runner.hand.len();
    decline(&mut b);
    assert!(installed(&b, selected));
    assert_eq!(b.game.runner.discard.len(), 3);
    assert_eq!(b.game.runner.hand.len(), before + 1);
}

// auditRigTargets:180
#[test]
fn capstone_draws_only_if_the_trashed_title_is_already_installed() {
    for matched in [true, false] {
        let mut b = table();
        let p = rig(&mut b, "capstone");
        let duplicate = hand(&mut b, "capstone");
        let other = hand(&mut b, "plascrete_carapace");
        let drawn = top(&mut b, "sure_gamble");
        let (chosen, kept) = if matched {
            (duplicate, other)
        } else {
            (other, duplicate)
        };
        ability(&mut b, p);
        take(&mut b, chosen);
        finish(&mut b);
        assert!(has(&b.game.runner.discard, chosen));
        assert!(has(&b.game.runner.hand, kept));
        assert_eq!(has(&b.game.runner.hand, drawn), matched);
        assert_eq!(has(&b.game.runner.deck, drawn), !matched);
        assert_eq!(b.game.runner.clicks, 3);
    }
}

// auditRigTargets:193
#[test]
fn blockade_runner_returns_one_card_from_either_part_of_the_grip() {
    for return_old in [false, true] {
        let mut b = table();
        let p = rig(&mut b, "blockade_runner");
        let held = hand(&mut b, "sure_gamble");
        let drawn = ["corroder", "daily_casts", "plascrete_carapace"].map(|s| top(&mut b, s));
        let returned = if return_old { held } else { drawn[1] };
        ability(&mut b, p);
        take(&mut b, returned);
        finish(&mut b);
        assert!(has(&b.game.runner.deck, returned));
        assert_eq!(b.game.runner.hand.len(), 3);
        for uid in std::iter::once(held).chain(drawn) {
            assert_eq!(has(&b.game.runner.hand, uid), uid != returned);
        }
        assert_eq!(b.game.runner.clicks, 2);
    }
}

// auditRigTargets:206
#[test]
fn the_chosen_central_alone_yields_its_agenda_for_jak_or_dorm_computer() {
    for jak in [true, false] {
        let mut b = table();
        let p = rig(&mut b, if jak { "jak_sinclair" } else { "dorm_computer" });
        let rd = top(&mut b, "project_atlas");
        let archive = discard(&mut b, "hostile_takeover");
        if jak {
            start(&mut b);
            if b.game.actions().contains(&Action::Answer(true)) {
                yes(&mut b);
            }
        } else {
            ability(&mut b, p);
        }
        route(&mut b, if jak { "rd" } else { "archives" });
        finish(&mut b);
        assert_eq!(b.game.runner.scored.len(), 1);
        assert!(has(&b.game.runner.scored, if jak { rd } else { archive }));
        if jak {
            assert!(has(&b.game.corp.discard, archive));
        } else {
            assert!(has(&b.game.corp.deck, rd));
            assert_eq!(piece(&b, p).power, 3);
        }
        assert_eq!(b.game.runner.clicks, if jak { 4 } else { 3 });
    }
}

// auditRigTargets:225
#[test]
fn maglectric_can_derez_either_a_remote_asset_or_ice_on_another_central() {
    for choose_ice in [false, true] {
        let mut b = table();
        let p = rig(&mut b, "maglectric_rapid_748_mod");
        let ice = live(&mut b, "ice_wall", "rd");
        let asset = live(&mut b, "nico_campaign", "new");
        let target = if choose_ice { ice } else { asset };
        b.present();
        b.run("hq");
        through(&mut b, |b| {
            offered(b, target).is_some() || b.game.actions().contains(&Action::Answer(true))
        });
        if offered(&b, target).is_none() {
            yes(&mut b);
        }
        take(&mut b, target);
        finish(&mut b);
        assert!(has(&b.game.runner.discard, p));
        assert_eq!(piece(&b, ice).rezzed, !choose_ice);
        assert_eq!(piece(&b, asset).rezzed, choose_ice);
    }
}

// auditRigTargets:237
#[test]
fn climactic_showdown_offers_only_the_challenged_servers_defender() {
    for site in ["rd", "archives"] {
        let mut b = table();
        b.game.corp.identity.id = crate::id("epiphany_analytica_nations_undivided").unwrap();
        let p = rig(&mut b, "climactic_showdown");
        // The rezzed copy prohibits the Runner from trashing it. That
        // restriction must not swallow the Corp's own affirmative answer.
        let rd = install(&mut b, "kessleroid", "rd");
        let archives = live(&mut b, "kessleroid", "archives");
        let (chosen, other) = if site == "rd" {
            (rd, archives)
        } else {
            (archives, rd)
        };
        start(&mut b);
        assign(&mut b, Some(site));
        assert!(offered(&b, other).is_none());
        take(&mut b, chosen);
        finish(&mut b);
        assert!(has(&b.game.corp.discard, chosen));
        // The Runner controls the resource, but the Corp trashes the ice.
        assert_eq!(b.game.corp.identity.power, 0);
        assert!(!b.game.this_turn.trashed_corp);
        // The Corp selected this layer. Choosing an unrezzed copy does
        // not disclose it to the Runner when it moves to Archives.
        let public = chosen == archives;
        assert_eq!(piece(&b, chosen).faceup, public);
        let runner = b.game.observe(Runner, &[]).unwrap();
        assert_eq!(runner.corp.discard.last().unwrap().id.is_some(), public);
        assert!(installed(&b, other));
        assert!(has(&b.game.runner.removed, p));
        assert_eq!(b.game.turn_effects.central_extra_access, 0);
    }
}

// auditRigChoices:409
#[test]
fn surrendering_the_challenged_wall_prevents_the_extra_access() {
    let mut b = table();
    let p = rig(&mut b, "climactic_showdown");
    let wall = install(&mut b, "ice_wall", "rd");
    let prize = top(&mut b, "project_atlas");
    top(&mut b, "hedge_fund");
    start(&mut b);
    assign(&mut b, Some("rd"));
    take(&mut b, wall);
    finish(&mut b);
    assert!(has(&b.game.runner.removed, p));
    assert!(has(&b.game.corp.discard, wall));
    b.run("rd");
    finish(&mut b);
    assert!(has(&b.game.corp.deck, prize));
}

// auditRigTargets:299
#[test]
fn detente_leaves_an_agenda_hosted_when_returning_two_operations() {
    let mut b = table();
    let p = rig(&mut b, "detente");
    let [agenda, a, c] =
        ["project_atlas", "hedge_fund", "biotic_labor"].map(|name| hand(&mut b, name));
    for uid in [agenda, a, c] {
        b.game.host_corp(uid, p).unwrap();
    }
    ability(&mut b, p);
    take(&mut b, a);
    take(&mut b, c);
    finish(&mut b);
    assert_eq!(b.game.hosted.len(), 1);
    assert_eq!(b.game.hosted[0].uid, agenda);
    assert_eq!(b.game.hosted[0].host, Some(p));
    assert_eq!(b.game.corp.hand.len(), 2);
    assert!(has(&b.game.corp.hand, a) && has(&b.game.corp.hand, c));
    assert_eq!(b.game.runner.clicks, 3);
}

// auditRigChoices:399
#[test]
fn detente_returns_both_agendas_as_a_cost_before_the_access_is_declined() {
    let mut b = table();
    let p = rig(&mut b, "detente");
    let prizes = ["project_atlas", "hostile_takeover"].map(|name| hand(&mut b, name));
    for uid in prizes {
        b.game.host_corp(uid, p).unwrap();
    }
    ability(&mut b, p);
    for u in prizes {
        if offered(&b, u).is_some() {
            take(&mut b, u);
        }
    }
    decline(&mut b);
    finish(&mut b);
    assert!(prizes.iter().all(|&uid| has(&b.game.corp.hand, uid)));
    assert!(b.game.runner.scored.is_empty());
    assert_eq!(b.game.runner.clicks, 3);
}

// auditRigTargets:309
#[test]
fn gachapon_returns_only_the_three_selected_titles_after_install() {
    let mut b = table();
    let p = rig(&mut b, "gachapon");
    let breaker = top(&mut b, "corroder");
    let keep = ["daily_casts", "sure_gamble", "gordian_blade"].map(|s| top(&mut b, s));
    let remove = ["dirty_laundry", "mimic"].map(|s| top(&mut b, s));
    ability(&mut b, p);
    take(&mut b, breaker);
    for uid in keep {
        take(&mut b, uid);
    }
    finish(&mut b);
    assert!(installed(&b, breaker));
    assert!(keep.into_iter().all(|u| has(&b.game.runner.deck, u)));
    assert!(remove.into_iter().all(|u| has(&b.game.runner.removed, u)));
    assert!(has(&b.game.runner.discard, p));
}

// auditRigTargets:321
#[test]
fn trashing_two_events_leaves_the_third_grip_card_for_either_payment() {
    for name in ["severnius_stim_implant", "carnivore"] {
        let mut b = table();
        let p = rig(&mut b, name);
        let a = hand(&mut b, "legwork");
        let c = hand(&mut b, "sure_gamble");
        let kept = hand(&mut b, "corroder");
        if name == "severnius_stim_implant" {
            top(&mut b, "project_atlas");
            top(&mut b, "hostile_takeover");
            ability(&mut b, p);
            amount(&mut b, 2);
            take(&mut b, a);
            take(&mut b, c);
            route(&mut b, "rd");
            finish(&mut b);
            assert_eq!(b.game.runner.points, 3);
        } else {
            let ice = top(&mut b, "ice_wall");
            b.run("rd");
            through(&mut b, |b| {
                b.offers().iter().any(|a| a["accessSource"] == "carnivore")
            });
            b.choose(|a| a["accessSource"] == "carnivore");
            take(&mut b, a);
            take(&mut b, c);
            finish(&mut b);
            assert!(has(&b.game.corp.discard, ice));
        }
        assert!(has(&b.game.runner.discard, a) && has(&b.game.runner.discard, c));
        assert_eq!(b.game.runner.hand.len(), 1);
        assert!(has(&b.game.runner.hand, kept));
    }
}

// auditRigTargets:343
#[test]
fn rosetta_uses_the_removed_programs_printed_cost_as_its_discount() {
    let mut b = table();
    let p = rig(&mut b, "rosetta_2_0");
    let cheap = rig(&mut b, "corroder");
    let dear = rig(&mut b, "gordian_blade");
    let next = top(&mut b, "yog_0");
    ability(&mut b, p);
    take(&mut b, dear);
    take(&mut b, next);
    finish(&mut b);
    assert!(has(&b.game.runner.removed, dear));
    assert!(installed(&b, cheap) && installed(&b, next));
    assert_eq!(b.game.runner.credits, 29);
}
