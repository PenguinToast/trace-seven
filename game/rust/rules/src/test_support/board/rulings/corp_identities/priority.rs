use super::search::{OB, destination};
use super::*;

const BAZ: &str = "barry_baz_wong_tri_maf_veteran";

fn rez(b: &Board, target: Uid) -> Option<usize> {
    b.game
        .actions()
        .iter()
        .position(|x| matches!(x,Action::Rez{uid,..} if *uid==target))
}

#[test]
fn baz_installs_fransofia_after_rez_in_time_to_bypass_the_ice() {
    ruling!(
        [1140],
        "Baz installs Fransofia after the rez and bypasses that ice"
    );
    let mut b = setup(Runner);
    identity(&mut b, BAZ);
    let ice = install(&mut b, "tithe", "rd");
    let ward = hand(&mut b, "fransofia_ward");
    b.game.corp.credits = 20;
    start_run(&mut b, "rd");
    resolve(&mut b, |b, a| {
        rez(b, ice)
            .or_else(|| card(b, a, ward))
            .or_else(|| accept(b))
    });
    assert!(has(&b.game.runner.discard, ward));
    assert_eq!(b.game.runner.hand.len(), 5);
}

#[test]
fn both_baz_windows_precede_the_program_lock_target() {
    ruling!(
        [1141, 1242],
        "both Baz opportunities precede Hafrún choosing the Boomerang"
    );
    // Smart resolves a sole mandatory target. A second installed card
    // also exercises the explicit choice from the reference ruling.
    for (early, multiple) in [(true, false), (false, false), (true, true), (false, true)] {
        let mut b = setup(Runner);
        identity(&mut b, OB);
        identity(&mut b, BAZ);
        let fuel = live(&mut b, "bass_ch1r180g4", "new");
        let ice = install(&mut b, "stavka", "rd");
        let lock = top(&mut b, "hafrun");
        let other = multiple.then(|| install(&mut b, "mayfly", ""));
        let boom = hand(&mut b, "boomerang");
        start_run(&mut b, "rd");
        b.game.rez(ice, 0).unwrap();
        settle(&mut b);
        let mut chose_target = false;
        let mut opportunities = Vec::new();
        for _ in 0..24 {
            let a = b.offers();
            let pick = if b.game.side == Runner && card(&b, &a, boom).is_some() {
                let second = piece(&b, lock).rezzed;
                opportunities.push(second);
                if early || second {
                    card(&b, &a, boom)
                } else {
                    pass(&a)
                }
            } else if b.game.side == Corp && card(&b, &a, boom).is_some() {
                chose_target = true;
                assert!(card(&b, &a, other.expect("additional target")).is_some());
                card(&b, &a, boom)
            } else if b.game.phase == Phase::Replace {
                pass(&a)
            } else {
                card(&b, &a, fuel)
                    .or_else(|| card(&b, &a, lock))
                    .or_else(|| card(&b, &a, ice))
                    .or_else(|| destination(&b, "rd"))
                    .or_else(|| {
                        b.game.actions().iter().position(
                            |a| matches!(a, Action::Select(uid) if has(&b.game.corp.hand,*uid)),
                        )
                    })
                    .or_else(|| accept(&b))
                    .or_else(|| pass(&a))
            };
            b.choose_index(
                pick.unwrap_or_else(|| panic!("unexpected offers: {a:?}")),
                None,
            );
            if b.game.run.as_ref().unwrap().break_lock(boom).is_some() {
                break;
            }
        }
        assert_eq!(
            opportunities,
            if early {
                vec![false]
            } else {
                vec![false, true]
            }
        );
        assert_eq!(chose_target, multiple);
        assert!(installed(&b, boom));
        let run = b.game.run.as_ref().unwrap();
        assert_eq!(run.break_locks.len(), 1);
        assert_eq!(run.break_lock(boom).unwrap().uid, lock);
    }
}

#[test]
fn mercury_adds_only_one_access_to_two_split_breaches_with_no_rows_broken() {
    ruling!(
        [870, 910, 912],
        "Mercury uses the breach server and one access across split breaches, including zero-sub ice (fixture)"
    );
    let mut b = setup(Runner);
    let id = identity(&mut b, "mercury_chrome_libertador");
    live(&mut b, "konjin", "archives");
    let event = play(&mut b, "divide_and_conquer");
    let mut granted = 0;
    resolve(&mut b, |b, a| {
        if b.game.prompt.is_some_and(|p| p.source == id) {
            granted += 1;
            return accept(b);
        }
        card(b, a, event)
    });
    assert_eq!(granted, 1);
    assert_eq!(b.accesses.len(), 3);
    assert!(b.accesses.iter().all(|s| s == "rd" || s == "hq"));
}

#[test]
fn rd_installs_preserve_depth_and_pay_for_other_ice() {
    ruling!(
        [907, 908, 1159],
        "R&D installs disclose depth and pay the ice install cost"
    );
    for epiphany in [true, false] {
        let mut b = setup(Corp);
        let id = identity(
            &mut b,
            if epiphany {
                "epiphany_analytica_nations_undivided"
            } else {
                "poetri_luxury_brands_all_the_rage"
            },
        );
        let ice = top(&mut b, "tithe");
        let other = top(&mut b, "hedge_fund");
        install(&mut b, "palisade", "rd");
        edit(&mut b, id).power = 1;
        finish(&mut b);
        if epiphany {
            roots::activate(&mut b, id);
        } else {
            b.game.trigger(id, crate::Event::Scored).unwrap();
            settle(&mut b);
        }
        resolve(&mut b, |b, a| {
            if b.game.phase == Phase::Replace {
                return pass(a);
            }
            card(b, a, ice)
                .or_else(|| destination(b, "rd"))
                .or_else(|| accept(b))
        });
        assert!(installed(&b, ice));
        assert_eq!(b.game.corp.deck[0].uid, other);
        assert_eq!(b.game.corp.credits, 4);
    }
}

#[test]
fn tatu_bola_swap_from_hq_enables_a_teia_in_another_remote() {
    ruling!([944], "Tatu-Bola swapping from HQ qualifies for A Teia");
    let mut b = setup(Runner);
    let ice = live(&mut b, "tatu_bola", "new");
    let wall = hand(&mut b, "tithe");
    let asset = hand(&mut b, "nico_campaign");
    identity(&mut b, "a_teia_ip_recovery");
    b.game.installed_hq = false;
    let server = site(&b, ice);
    start_run(&mut b, &server);
    b.game.trigger(ice, crate::Event::PassedIce).unwrap();
    settle(&mut b);
    resolve(&mut b, |b, a| {
        card(b, a, wall)
            .or_else(|| card(b, a, asset))
            .or_else(|| destination(b, "new"))
            .or_else(|| accept(b))
    });
    assert!(installed(&b, wall) && installed(&b, asset));
    assert_ne!(site(&b, asset), site(&b, wall));
}

#[test]
fn a_teia_can_exhaust_remote_capacity_inside_mitosis() {
    ruling!(
        [946],
        "A Teia fills the second remote during the first Mitosis installation"
    );
    let mut b = setup(Corp);
    identity(&mut b, "a_teia_ip_recovery");
    let first = hand(&mut b, "nico_campaign");
    let second = hand(&mut b, "urtica_cipher");
    play(&mut b, "mitosis");
    resolve(&mut b, |b, a| {
        card(b, a, first)
            .or_else(|| card(b, a, second))
            .or_else(|| destination(b, "new"))
    });
    assert_eq!(b.game.servers.len(), 5);
    assert_eq!(piece(&b, first).advancement, 2);
    assert!(installed(&b, second));
    assert_eq!(piece(&b, second).advancement, 0);
    assert!(!b.game.can_create_remote());
}

#[test]
fn a_teia_keeps_two_remotes_and_game_trashes_the_remaining_root_and_defender() {
    ruling!(
        [1101, 1102],
        "A Teia chooses two remotes and the game, not either player, removes the rest (fixture)"
    );
    let mut b = setup(Runner);
    identity(&mut b, "a_teia_ip_recovery");
    play(&mut b, "employee_strike");
    finish(&mut b);
    let remotes = [(); 3].map(|_| live(&mut b, "nico_campaign", "new"));
    let server = site(&b, remotes[1]);
    let ice = live(&mut b, "kessleroid", &server);
    let scored = hand(&mut b, "offworld_office");
    b.game.award(scored, Corp).unwrap();
    settle(&mut b);
    for keep in [remotes[0], remotes[2]] {
        let key = site(&b, keep);
        exact(&mut b, Action::CorpChoice(Choice::KeepRemote(key)));
    }
    assert_eq!(b.game.servers.len(), 5);
    for target in [remotes[1], ice] {
        assert!(has(&b.game.corp.discard, target));
        assert!(b.game.activity().events.iter().any(
            |e| matches!(&e.fact,crate::Occurrence::Trash{card,by:None,..} if card.uid==target)
        ));
    }
}

#[test]
fn the_corp_selects_the_hq_card_to_pay_the_connection_surcharge() {
    ruling!(
        [979],
        "the Corp chooses which HQ card to trash for Sebastião’s connection surcharge"
    );
    let mut b = table();
    identity(&mut b, "sebastiao_souza_pessoa_activist_organizer");
    let resource = install(&mut b, "avgustina_ivanovskaya", "");
    let payment = hand(&mut b, "hedge_fund");
    b.game.runner.tags = 1;
    roots::start(&mut b);
    exact(&mut b, Action::trash(resource));
    select(&mut b, payment);
    assert!(has(&b.game.corp.discard, payment));
    assert!(has(&b.game.runner.discard, resource));
}

#[test]
fn additional_tags_prevent_the_connection_reward_but_being_considered_tagged_does_not() {
    ruling!(
        [980, 981],
        "being tagged differs from having a tag for Sebastião (Paparazzi and Acme fixtures)"
    );
    let mut b = setup(Runner);
    identity(&mut b, "sebastiao_souza_pessoa_activist_organizer");
    identity(&mut b, "acme_consulting_the_truth_you_need");
    let resource = hand(&mut b, "avgustina_ivanovskaya");
    let ice = live(&mut b, "ice_wall", "rd");
    start_run(&mut b, "rd");
    run::encounter_ice(&mut b.game, ice).unwrap();
    b.game.tag(1).unwrap();
    settle(&mut b);
    resolve(&mut b, |b, a| card(b, a, resource));
    assert!(has(&b.game.runner.hand, resource));
    b.game.remove_tags_by(Runner, 1).unwrap();
    install(&mut b, "paparazzi", "");
    b.game.tag(1).unwrap();
    settle(&mut b);
    resolve(&mut b, |b, a| card(b, a, resource).or_else(|| accept(b)));
    assert!(installed(&b, resource));
}

#[test]
fn nuvem_can_reward_sabotage_and_resolves_after_a_terminal_operation() {
    ruling!(
        [1039, 1040],
        "Nuvem rewards Marrow sabotage and still processes a terminal operation"
    );
    for marrow in [true, false] {
        let mut b = setup(Corp);
        identity(&mut b, "nuvem_sa_law_of_the_land");
        let top = b.game.corp.deck[0].uid;
        if marrow {
            install(&mut b, "marrow", "");
            score(&mut b, "superconducting_hub");
        } else {
            b.game.stolen_last_turn = true;
            b.game.interference_last_turn = true;
            play(&mut b, "active_policing");
        }
        resolve(&mut b, |b, _| (!marrow).then(|| accept(b)).flatten());
        assert!(has(&b.game.corp.discard, top));
        assert_eq!(b.game.corp.credits, 7);
    }
}

#[test]
fn thunderbolt_strength_and_the_granted_row_expire_at_the_same_run_boundary() {
    ruling!(
        [1053],
        "Thunderbolt strength and subroutine expire together at run end"
    );
    let mut b = setup(Runner);
    identity(&mut b, "thunderbolt_armaments_peace_through_power");
    let ice = install(&mut b, "tithe", "rd");
    let base = piece(&b, ice).id.card().strength.unwrap();
    let mut checked = false;
    start_run(&mut b, "rd");
    resolve(&mut b, |b, _| {
        if let Some(r) = b
            .game
            .run
            .as_ref()
            .filter(|r| r.phase == run::Window::EncounterIce)
        {
            checked = true;
            assert_eq!(run::strength(&b.game, ice), Some(base + 1));
            assert_eq!(r.subs.len(), 3);
        }
        rez(b, ice)
    });
    assert!(checked);
    assert_eq!(run::strength(&b.game, ice), Some(base));
    assert_eq!(run::live_subroutines(&b.game, piece(&b, ice)).count(), 2);
}

#[test]
fn gemilang_bonus_clicks_cannot_survive_a_terminal_operation() {
    ruling!(
        [1131],
        "Gemilang Arena bonus clicks cannot survive a terminal play"
    );
    let mut b = setup(Corp);
    let id = identity(&mut b, "nebula_talent_management_making_stars");
    edit(&mut b, id).face = 1;
    b.game.stolen_last_turn = true;
    b.game.interference_last_turn = true;
    play(&mut b, "active_policing");
    resolve(&mut b, |_, _| None);
    assert_eq!(b.game.corp.clicks, 0);
}

#[test]
fn dewi_checks_memory_after_the_first_success_reaction_installs() {
    ruling!(
        [1146],
        "Dewi checks memory after earlier successful-run instructions resolve"
    );
    let mut b = setup(Runner);
    let id = identity(&mut b, "dewi_subrotoputri_pedagogical_dhalang");
    for name in ["unity", "cleaver", "leech"] {
        install(&mut b, name, "");
    }
    b.game.runner.credits = 15;
    let target = hand(&mut b, "fermenter");
    let event = play(&mut b, "illumination");
    resolve(&mut b, |b, a| {
        card(b, a, event)
            .or_else(|| card(b, a, id))
            .or_else(|| card(b, a, target))
            .or_else(|| {
                b.game
                    .prompt
                    .is_some_and(|p| p.source == id)
                    .then(|| accept(b))
                    .flatten()
            })
            .or_else(|| pass(a))
            .or_else(|| accept(b))
    });
    assert_eq!(runner::memory(&b.game), runner::max_memory(&b.game));
    assert_ne!(piece(&b, id).face, 0);
}
