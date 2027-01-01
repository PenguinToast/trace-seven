//! Installed and hidden copies, trace ties and central offers.
use super::super::identity::{amount, through};
use super::*;
use crate::Kind;

#[test]
fn kakurenbo_installs_the_just_trashed_hidden_agenda_and_conceals_archives() {
    let mut b = prepared();
    let target = hand(&mut b, "project_atlas");
    let old = discard(&mut b, "hedge_fund");
    let op = play(&mut b, "kakurenbo");
    resolve(&mut b, |b| offered(b, target).unwrap_or_else(|| pass(b).0));
    assert!(has(&b.game.corp.removed, op));
    assert!(installed(&b, target));
    assert_eq!(piece(&b, target).advancement, 2);
    assert!(!piece(&b, target).faceup);
    assert!(!piece(&b, old).faceup);
}

#[test]
fn bring_them_home_can_buy_a_third_card_at_threat() {
    let mut b = prepared();
    let grip = b.game.runner.hand.clone();
    play(&mut b, "bring_them_home");
    boolean(&mut b, true);
    skip(&mut b);
    assert_eq!(b.game.corp.credits, 18 - price("bring_them_home"));
    assert_eq!(
        grip.iter()
            .filter(|p| has(&b.game.runner.deck, p.uid))
            .count(),
        3
    );
}

#[test]
fn refusing_hangeki_scores_a_negative_agenda_without_accessing_the_trap() {
    let mut b = prepared();
    let trap = install(&mut b, "snare", "new");
    b.game.last_runner.trashed_corp = true;
    let grip = b.game.runner.hand.len();
    let op = play(&mut b, "hangeki");
    if b.game.actions().contains(&Action::Select(trap)) {
        select(&mut b, trap);
    }
    boolean(&mut b, false);
    assert!(has(&b.game.runner.scored, op));
    assert_eq!(b.game.runner.hand.len(), grip);
    assert!(b.accesses.is_empty());
    assert!(installed(&b, trap));
    assert_eq!(b.game.runner.points, 2);
}

#[test]
fn death_and_taxes_and_subliminal_messaging_allow_independent_declines() {
    let mut b = prepared();
    play(&mut b, "death_and_taxes");
    let before = b.game.corp.credits;
    let kati = install(&mut b, "kati_jones", "");
    boolean(&mut b, false);
    b.game.trash_by(Runner, kati).unwrap();
    b.game.settle().unwrap();
    if pending(&b) {
        boolean(&mut b, false);
    }
    assert!(has(&b.game.runner.discard, kati));
    assert_eq!(b.game.corp.credits, before);
    let message = play(&mut b, "subliminal_messaging");
    b.game.serial += 1;
    b.game.begin_turn(Corp).unwrap();
    b.game.settle().unwrap();
    through(&mut b, |b| {
        b.game.prompt.is_some_and(|p| p.source == message)
            || b.game.start_question().is_some_and(|q| q.source == message)
    });
    boolean(&mut b, false);
    assert!(has(&b.game.corp.discard, message));
}

#[test]
fn game_over_trashes_only_the_named_type_including_no_targets_for_events() {
    for kind in [Kind::Hardware, Kind::Resource, Kind::Event] {
        let mut b = prepared();
        let resource = install(&mut b, "kati_jones", "");
        let hardware = install(&mut b, "akamatsu_mem_chip", "");
        let credits = b.game.runner.credits;
        play(&mut b, "game_over");
        named_kind(&mut b, kind);
        skip(&mut b);
        assert_eq!(b.game.runner.credits, credits);
        for (uid, target) in [(hardware, Kind::Hardware), (resource, Kind::Resource)] {
            assert_eq!(has(&b.game.runner.discard, uid), kind == target);
            assert_eq!(installed(&b, uid), kind != target);
        }
        assert_eq!(b.game.bad_pub, 1);
    }
}

#[test]
fn the_all_seeing_i_can_leave_bad_publicity_while_trashing_every_resource() {
    let mut b = prepared();
    let a = install(&mut b, "kati_jones", "");
    let c = install(&mut b, "daily_casts", "");
    b.game.bad_pub = 1;
    play(&mut b, "the_all_seeing_i");
    boolean(&mut b, false);
    assert_eq!(b.game.bad_pub, 1);
    assert!(has(&b.game.runner.discard, a));
    assert!(has(&b.game.runner.discard, c));
}

#[test]
fn paid_trace_ties_preserve_tags_grip_and_each_eligible_copy() {
    for (print, base) in [
        ("door_to_door", 1),
        ("enforcing_loyalty", 3),
        ("foxfire", 7),
        ("hard_hitting_news", 4),
        ("hatchet_job", 5),
        ("manhunt", 2),
        ("midseason_replacements", 6),
        ("power_grid_overload", 2),
        ("punitive_counterstrike", 5),
        ("scapenet", 7),
        ("sea_source", 3),
        ("snatch_and_grab", 3),
        ("threat_level_alpha", 1),
        ("trojan_horse", 4),
    ] {
        let mut b = prepared();
        let rig = [
            "kati_jones",
            "akamatsu_mem_chip",
            "self_modifying_code",
            "cookbook",
        ]
        .map(|p| install(&mut b, p, ""));
        b.game.runner.credits = 12;
        b.game.last_runner.attempted = true;
        b.game.accessed_turn = b.game.serial.checked_sub(1);
        b.game.last_runner.stolen_points = 3;
        let grip: Vec<_> = b.game.runner.hand.iter().map(|p| p.uid).collect();
        play(&mut b, print);
        if print == "door_to_door" {
            b.game.begin_turn(Runner).unwrap();
            b.game.settle().unwrap();
        } else if print == "manhunt" {
            runner(&mut b);
            b.run("archives");
        }
        through(&mut b, |b| b.game.actions().contains(&Action::Bid(1)));
        assert_eq!(b.game.side, Corp);
        exact(&mut b, Action::Bid(1));
        assert_eq!(b.game.side, Runner);
        exact(&mut b, Action::Bid(base + 1));
        if print == "manhunt" {
            finish(&mut b);
        }
        assert_eq!(b.game.runner.credits, 12 - base - 1, "{print}");
        assert_eq!(b.game.corp.credits, 20 - price(print) - 1, "{print}");
        assert_eq!(b.game.runner.tags, 2, "{print}");
        assert_eq!(
            b.game.runner.hand.iter().map(|p| p.uid).collect::<Vec<_>>(),
            grip,
            "{print}"
        );
        assert!(rig.iter().all(|&uid| installed(&b, uid)), "{print}");
    }
}

#[test]
fn grip_inspection_accepts_every_type_and_only_counts_or_moves_matches() {
    for print in ["standard_procedure", "focus_group", "touch_ups"] {
        for kind in [
            Kind::Event,
            Kind::Resource,
            Kind::Program,
            Kind::Hardware,
            Kind::Asset,
            Kind::Upgrade,
            Kind::Agenda,
            Kind::Operation,
            Kind::Ice,
            Kind::Identity,
        ] {
            let mut b = prepared();
            let wall = install(&mut b, "ice_wall", "hq");
            let unused = std::mem::take(&mut b.game.runner.hand);
            b.game.runner.deck.extend(unused);
            let cards = ["sure_gamble", "cleaver", "akamatsu_mem_chip", "kati_jones"]
                .map(|p| hand(&mut b, p));
            let matching = cards
                .iter()
                .copied()
                .find(|&uid| piece(&b, uid).id.card().kind == kind);
            play(&mut b, print);
            if b.game.actions().contains(&Action::Select(wall)) {
                select(&mut b, wall);
            }
            named_kind(&mut b, kind);
            let n = i16::from(matching.is_some());
            match (print, matching) {
                ("focus_group", Some(_)) => {
                    amount(&mut b, 1);
                    if pending(&b) {
                        select(&mut b, wall);
                    }
                }
                ("touch_ups", Some(uid)) => select(&mut b, uid),
                _ => {}
            }
            skip(&mut b);
            let (advance, credits) = match print {
                "touch_ups" => (2, 0),
                "focus_group" => (n, -n),
                _ => (0, 2 * n),
            };
            assert_eq!(piece(&b, wall).advancement, advance, "{print} {kind:?}");
            assert_eq!(
                b.game.corp.credits,
                20 - price(print) + credits,
                "{print} {kind:?}"
            );
            for uid in cards {
                let returned = print == "touch_ups" && Some(uid) == matching;
                assert_eq!(has(&b.game.runner.deck, uid), returned);
                assert_eq!(has(&b.game.runner.hand, uid), !returned);
            }
        }
    }
}

#[test]
fn an_offer_you_cant_refuse_either_gives_the_runner_the_central_agenda_or_scores_itself() {
    for server in ["rd", "hq", "archives"] {
        for yes in [true, false] {
            let mut b = fixture();
            let old = std::mem::take(&mut b.game.corp.hand);
            b.game.corp.deck.extend(old);
            let q = match server {
                "rd" => top(&mut b, "hostile_takeover"),
                "hq" => hand(&mut b, "hostile_takeover"),
                _ => discard(&mut b, "hostile_takeover"),
            };
            let op = play(&mut b, "an_offer_you_cant_refuse");
            central(&mut b, server);
            boolean(&mut b, yes);
            if yes {
                through(&mut b, |b| {
                    b.offers().iter().any(|a| a["access"] == "steal")
                        || has(&b.game.runner.scored, q)
                });
                if !has(&b.game.runner.scored, q) {
                    b.choose(|a| a["access"] == "steal");
                }
            }
            assert_eq!(has(&b.game.runner.scored, q), yes, "{server}");
            assert_eq!(has(&b.game.corp.scored, op), !yes, "{server}");
        }
    }
}

#[test]
fn mismatched_hyoubu_bids_deny_the_agenda_without_erasing_run_success() {
    for site in ["archives", "rd"] {
        let mut b = fixture();
        let q = if site == "rd" {
            top(&mut b, "hostile_takeover")
        } else {
            discard(&mut b, "hostile_takeover")
        };
        play(&mut b, "hyoubu_precog_manifold");
        central(&mut b, site);
        runner(&mut b);
        b.run(site);
        through(&mut b, |b| {
            b.offers().iter().any(|a| a["pickPurpose"] == "psiBid")
        });
        amount(&mut b, 1);
        amount(&mut b, 0);
        assert_eq!(b.game.this_turn.successful.servers(), [site]);
        assert!(!b.game.this_turn.breached.iter().any(|s| s == site));
        assert!(!has(&b.game.runner.scored, q));
    }
}

#[test]
fn sunset_reorders_only_the_selected_central_or_remote() {
    for site in ["archives", "rd", "hq", "remote1"] {
        let mut b = fixture();
        install(&mut b, "pad_campaign", "new");
        let sites = ["archives", "rd", "hq", "remote1"].map(|s| {
            (
                s,
                install(&mut b, "ice_wall", s),
                install(&mut b, "archer", s),
            )
        });
        play(&mut b, "sunset");
        exact(
            &mut b,
            Action::CorpChoice(crate::corp_extra::orders::Choice::MoveTo(site.into())),
        );
        let &(_, inner, outer) = sites.iter().find(|(s, _, _)| *s == site).unwrap();
        select(&mut b, outer);
        if pending(&b) {
            select(&mut b, inner);
        }
        for (s, a, c) in sites {
            let expected = if s == site { [c, a] } else { [a, c] };
            assert_eq!(
                b.game
                    .server(s)
                    .unwrap()
                    .ice
                    .iter()
                    .map(|p| p.uid)
                    .collect::<Vec<_>>(),
                expected
            );
        }
    }
}
