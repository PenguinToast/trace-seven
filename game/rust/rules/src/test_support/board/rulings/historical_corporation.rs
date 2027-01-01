//! Historical Corp interactions, including simultaneous choices and costs.
use super::{
    corp_agendas::setup,
    corp_assets::{accept, turn_start},
    *,
};

#[test]
fn hq_and_rd_access_do_not_disclose_alliance_registration_discounts() {
    ruling!(alliance_registration.access);
    for name in [
        "consulting_visit",
        "salems_hospitality",
        "executive_search_firm",
        "heritage_committee",
        "ibrahim_salem",
        "jeeves_model_bioroids",
        "mumba_temple",
        "museum_of_history",
        "pad_factory",
        "product_recall",
        "raman_rai",
    ] {
        for server in ["rd", "hq"] {
            let offers = [false, true].map(|discount| {
                let mut decks = crate::test_support::rig::starter_decks();
                let core = if discount {
                    &[
                        ("pad_campaign", 3),
                        ("hedge_fund", 31),
                        ("hostile_takeover", 6),
                        ("snare", 6),
                        ("breaking_news", 6),
                        ("eli_1_0", 6),
                    ][..]
                } else {
                    &[("wall_of_static", 20)][..]
                };
                let target = id(name).unwrap();
                decks[0].copies = core
                    .iter()
                    .flat_map(|&(print, n)| std::iter::repeat_n(id(print).unwrap(), n))
                    .chain([target])
                    .collect();
                let mut b = Board::start(
                    crate::Game::new("alliance", decks).unwrap(),
                    "alliance".into(),
                );
                act(&mut b, Runner);
                b.game.serial = 1;
                let corp = &mut b.game.corp;
                corp.removed.append(&mut corp.hand);
                corp.removed.append(&mut corp.deck);
                let offset = corp.removed.iter().position(|p| p.id == target).unwrap();
                let p = corp.removed.remove(offset);
                if server == "rd" {
                    corp.deck.push(p)
                } else {
                    corp.hand.push(p)
                }
                start_run(&mut b, server);
                let mut decisions = vec![];
                resolve(&mut b, |b, rows| {
                    let v = frame(b, b.game.side);
                    decisions.push((
                        b.game.side,
                        v["promptMessage"].clone(),
                        rows.iter()
                            .map(|x| (&x["kind"], &x["labelMessage"]))
                            .map(|(k, l)| (k.clone(), l.clone()))
                            .collect::<Vec<_>>(),
                    ));
                    None
                });
                decisions
            });
            assert_eq!(offers[0], offers[1], "{server} {name}");
        }
    }
}

#[test]
fn hyoubu_sees_qualifying_operation_returns_even_if_already_faceup() {
    ruling!(subliminal_messaging);
    for faceup in [true, false] {
        let mut b = setup(Corp);
        identity(&mut b, "hyoubu_institute_absolute_clarity");
        let op = roots::archived(
            &mut b,
            if faceup {
                "subliminal_messaging"
            } else {
                "hedge_fund"
            },
        );
        edit(&mut b, op).faceup = faceup;
        if !faceup {
            live(&mut b, "clone_suffrage_movement", "new");
        }
        let credits = b.game.corp.credits;
        turn_start(&mut b);
        resolve(&mut b, |b, a| accept(b).or_else(|| card(b, a, op)));
        assert!(has(&b.game.corp.hand, op));
        assert_eq!(b.game.corp.credits, credits + 1);
    }
}

#[test]
fn returning_the_last_ice_can_enable_a_political_asset_in_the_same_window() {
    ruling!(sensie_actors_union);
    for print in [
        "sensie_actors_union",
        "bio_ethics_association",
        "clone_suffrage_movement",
        "commercial_bankers_group",
    ] {
        let mut b = setup(Corp);
        let blue_sun = identity(&mut b, "blue_sun_powering_the_future");
        let asset = live(&mut b, print, "new");
        let remote = site(&b, asset);
        let ice = live(&mut b, "ice_wall", &remote);
        let op = roots::archived(&mut b, "hedge_fund");
        let bottom = b.game.corp.hand[0].uid;
        let credits = b.game.corp.credits;
        turn_start(&mut b);
        resolve(&mut b, |b, a| {
            card(b, a, blue_sun)
                .or_else(|| card(b, a, if installed(b, ice) { ice } else { bottom }))
                .or_else(|| card(b, a, op))
                .or_else(|| accept(b))
        });
        assert!(has(&b.game.corp.hand, ice), "{print}");
        match print {
            "sensie_actors_union" => assert_eq!(b.game.corp.deck.last().unwrap().uid, bottom),
            "bio_ethics_association" => assert_eq!(b.game.runner.hand.len(), 4),
            "clone_suffrage_movement" => assert!(has(&b.game.corp.hand, op)),
            _ => assert_eq!(b.game.corp.credits, credits + 4),
        }
    }
}

#[test]
fn every_terminal_ends_subcontract_before_the_second_operation() {
    ruling!(hard_hitting_news);
    for name in [
        "hard_hitting_news",
        "stock_buy_back",
        "preemptive_action",
        "friends_in_high_places",
        "violet_level_clearance",
        "psychokinesis",
        "mca_informant",
    ] {
        let mut b = setup(Corp);
        let kati = install(&mut b, "kati_jones", "");
        b.game.corp.hand.clear();
        b.game.last_runner.attempted = true;
        b.game.runner.tags = 1;
        b.game.corp.credits = 20;
        roots::archived(&mut b, "ice_wall");
        scored(&mut b, Runner, "hostile_takeover");
        let op = hand(&mut b, name);
        let hedge = hand(&mut b, "hedge_fund");
        b.hold(Corp, "end-window");
        let parent = play(&mut b, "subcontract");
        for _ in 0..28 {
            if matches!(b.game.phase, Phase::End | Phase::Discard) {
                break;
            }
            let rows = b.offers();
            let index = card(&b, &rows, op)
                .or_else(|| card(&b, &rows, hedge))
                .or_else(|| card(&b, &rows, kati))
                .or_else(|| rows.iter().position(|r| r["mode"] == 0))
                .or_else(|| pass(&rows))
                .or_else(|| (rows.len() == 1).then_some(0))
                .unwrap_or_else(|| panic!("{name} {rows:?}"));
            b.choose_index(index, None);
        }
        assert!(
            matches!(b.game.phase, Phase::End | Phase::Discard),
            "{name}"
        );
        assert_eq!(b.game.corp.clicks, 0);
        assert!(has(&b.game.corp.hand, hedge));
        assert!(has(&b.game.corp.discard, parent));
        if name == "mca_informant" {
            assert_eq!(piece(&b, op).host, Some(kati));
        }
        if name == "preemptive_action" {
            assert!(has(&b.game.corp.removed, op));
        }
    }
}

#[test]
fn consulting_visit_shuffle_forgets_remaining_diagnostics_choices_without_trashing_them() {
    ruling!(consulting_visit_diagnostics);
    let mut b = setup(Corp);
    b.game.corp.credits = 12;
    let bank = top(&mut b, "ice_wall");
    let second = top(&mut b, "hedge_fund");
    let visit = top(&mut b, "consulting_visit");
    let third = top(&mut b, "beanstalk_royalties");
    let before = piece(&b, third).handle;
    play(&mut b, "accelerated_diagnostics");
    resolve(&mut b, |b, a| {
        card(b, a, visit)
            .or_else(|| card(b, a, second))
            .or_else(|| card(b, a, third))
            .or_else(|| accept(b))
    });
    assert!(has(&b.game.corp.discard, visit));
    assert!(has(&b.game.corp.discard, second));
    assert!(has(&b.game.corp.deck, third));
    assert_ne!(piece(&b, third).handle, before);
    assert!(has(&b.game.corp.deck, bank));
}

#[test]
fn city_hall_can_search_an_empty_deck_or_shuffle_without_finding_anything() {
    ruling!(mumbad_city_hall);
    let mut b = setup(Corp);
    let city = live(&mut b, "mumbad_city_hall", "new");
    b.game.corp.deck.clear();
    finish(&mut b);
    roots::activate(&mut b, city);
    resolve(&mut b, |_, _| None);
    assert_eq!(b.game.corp.clicks, 2);
    for name in ["hedge_fund", "consulting_visit"] {
        b.game.corp.credits = 0;
        let target = top(&mut b, name);
        let before = piece(&b, target).handle;
        roots::activate(&mut b, city);
        resolve(&mut b, |_, _| None);
        assert!(has(&b.game.corp.deck, target));
        assert_ne!(piece(&b, target).handle, before);
        b.game.trash_private_card(target).unwrap();
    }
}

#[test]
fn clearing_every_tag_counter_leaves_additional_tags_in_force() {
    ruling!(mca_informant);
    for acme in [true, false] {
        let mut b = setup(if acme { Runner } else { Corp });
        if acme {
            identity(&mut b, "acme_consulting_the_truth_you_need");
            let ice = live(&mut b, "ice_wall", "rd");
            start_run(&mut b, "rd");
            run::encounter_ice(&mut b.game, ice).unwrap();
            settle(&mut b);
        } else {
            let host = install(&mut b, "kati_jones", "");
            play(&mut b, "mca_informant");
            if b.game.actions().contains(&Action::Select(host)) {
                select(&mut b, host);
            }
        }
        b.game.runner.tags = 1;
        b.game.remove_tags_by(Runner, 2).unwrap();
        assert_eq!(b.game.runner.tags, 0);
        assert_eq!(b.game.effective_tags(), 1);
    }
}

#[test]
fn bad_times_can_force_trashing_programs_in_either_memory_pool() {
    ruling!(bad_times_restricted_memory);
    for restricted in [false, true] {
        let mut b = setup(Corp);
        install(&mut b, "deep_red", "");
        let regular =
            ["corroder", "mimic", "gordian_blade", "mimic"].map(|p| install(&mut b, p, ""));
        let chess = ["rook", "bishop", "knight"].map(|p| install(&mut b, p, ""));
        b.game.runner.tags = 1;
        play(&mut b, "bad_times");
        let picks = if restricted { &chess[..] } else { &regular[..] };
        exact(
            &mut b,
            Action::CorpChoice(crate::corp_extra::orders::Choice::Memory {
                virus: 0,
                chess: if restricted { 2 } else { 0 },
                utility: 0,
            }),
        );
        resolve(&mut b, |b, a| picks.iter().find_map(|&uid| card(b, a, uid)));
        assert!(
            picks[..2]
                .iter()
                .all(|&uid| has(&b.game.runner.discard, uid))
        );
        assert_eq!(runner::unused_memory(&b.game), 0);
    }
}

#[test]
fn foundry_can_shuffle_only_despite_an_existing_copy() {
    ruling!(the_foundry_refining_the_process);
    let mut b = setup(Corp);
    identity(&mut b, "the_foundry_refining_the_process");
    let copy = top(&mut b, "tithe");
    let before = piece(&b, copy).handle;
    live(&mut b, "tithe", "rd");
    resolve(&mut b, |b, _| accept(b));
    assert!(has(&b.game.corp.deck, copy));
    assert_ne!(piece(&b, copy).handle, before);
}

#[test]
fn yale_is_rewarded_for_spending_a_counter_but_not_for_trashing_himself() {
    ruling!(mark_yale);
    let mut b = table();
    let yale = live(&mut b, "mark_yale", "new");
    let target = scored(&mut b, Corp, "hostile_takeover");
    edit(&mut b, target).agenda = 1;
    roots::start(&mut b);
    let before = b.game.corp.credits;
    ability(&mut b, yale, 1);
    resolve(&mut b, |b, a| card(b, a, target));
    assert_eq!(b.game.corp.credits, before + 3);
    ability(&mut b, yale, 0);
    assert!(has(&b.game.corp.discard, yale));
    assert_eq!(b.game.corp.credits, before + 5);
}

#[test]
fn installing_the_last_card_under_housekeeping_does_not_flatline() {
    ruling!(housekeeping);
    let mut b = setup(Corp);
    play(&mut b, "housekeeping");
    act(&mut b, Runner);
    b.game.runner.hand.clear();
    let imp = install(&mut b, "imp", "");
    assert!(installed(&b, imp));
    assert!(b.game.runner.hand.is_empty());
    assert_eq!(b.game.winner, None);
}

#[test]
fn allele_repression_can_take_itself_back_after_paying_its_trash_cost() {
    ruling!(allele_repression);
    let mut b = table();
    let source = live(&mut b, "allele_repression", "new");
    let other = hand(&mut b, "hedge_fund");
    edit(&mut b, source).advancement = 1;
    roots::start(&mut b);
    roots::activate(&mut b, source);
    resolve(&mut b, |b, a| {
        card(b, a, other).or_else(|| card(b, a, source))
    });
    assert!(has(&b.game.corp.hand, source));
    assert!(has(&b.game.corp.discard, other));
}

#[test]
fn sacrifice_uses_beales_extra_point_and_pays_only_for_removed_publicity() {
    ruling!(sacrifice);
    for n in [0, 1, 4] {
        let mut b = setup(Corp);
        let target = scored(&mut b, Corp, "project_beale");
        edit(&mut b, target).agenda = 1;
        b.game.corp.points = 3;
        b.game.bad_pub = n;
        let op = hand(&mut b, "sacrifice");
        let price = piece(&b, op).id.card().cost.unwrap();
        assert!(playable(&b, op));
        let before = b.game.corp.credits;
        play_copy(&mut b, op);
        resolve(&mut b, |b, a| card(b, a, target));
        assert_eq!(b.game.bad_pub, n.saturating_sub(3));
        assert_eq!(b.game.corp.credits, before - price + i16::from(n.min(3)));
    }
}

#[test]
fn employee_strike_suppresses_both_play_observers_before_any_payout() {
    ruling!(targeted_marketing);
    let mut b = setup(Corp);
    let azmari = identity(&mut b, "azmari_edtech_shaping_the_future");
    let ad = play(&mut b, "targeted_marketing");
    exact(&mut b, Action::Name(id("employee_strike").unwrap()));
    finish(&mut b);
    b.game.trigger(azmari, crate::Event::DiscardEnded).unwrap();
    settle(&mut b);
    exact(
        &mut b,
        Action::CorpChoice(crate::corp_extra::orders::Choice::Type(crate::Kind::Event)),
    );
    act(&mut b, Runner);
    let before = b.game.corp.credits;
    let strike = play(&mut b, "employee_strike");
    assert!(has(&b.game.corp.discard, ad));
    assert_eq!(b.game.identity_suppressor(Corp).unwrap().uid, strike);
    assert_eq!(b.game.corp.credits, before);
}

#[test]
fn jemison_forfeits_actual_points_before_quarantine_discounts_by_printed_points() {
    ruling!(jemison_astronautics_sacrifice_audacity_success);
    for (value, counters, price) in [("normal", 2, 1), ("graffiti", 1, 4), ("converted", 2, 3)] {
        let mut b = table();
        identity(&mut b, "jemison_astronautics_sacrifice_audacity_success");
        let sys = live(&mut b, "quarantine_system", "new");
        let belt = install(&mut b, "asteroid_belt", "rd");
        let target = if value == "converted" {
            let mut p = super::super::identity::copy(&mut b, "clones_are_not_people");
            p.faceup = true;
            p.score_value = Some(1);
            let uid = p.uid;
            b.game.enter_score_area(p, Corp, false).unwrap();
            uid
        } else {
            let uid = scored(&mut b, Corp, "hostile_takeover");
            if value == "graffiti" {
                let graffiti = super::super::identity::copy(&mut b, "political_graffiti");
                b.game.attach_condition(graffiti, uid).unwrap();
            }
            uid
        };
        roots::start(&mut b);
        let before = b.game.corp.credits;
        roots::activate(&mut b, sys);
        resolve(&mut b, |b, a| {
            card(b, a, target)
                .or_else(|| card(b, a, belt))
                .or_else(|| accept(b))
        });
        assert_eq!(piece(&b, belt).advancement, counters, "{value}");
        assert!(piece(&b, belt).rezzed, "{value}");
        assert_eq!(b.game.corp.credits, before - price, "{value}");
    }
}

fn bid(rows: &[Value], n: i16) -> Option<usize> {
    rows.iter()
        .position(|v| v["mode"] == n || v["bid"] == n || v["amountOffer"]["value"] == n)
}

fn install_at_new(b: &Board, a: &[Value]) -> Option<usize> {
    a.iter()
        .position(|v| v["server"] == "new" || v["mode"] == "new")
        .or_else(|| accept(b))
}

mod interrupts;
mod operations;
mod windows;
