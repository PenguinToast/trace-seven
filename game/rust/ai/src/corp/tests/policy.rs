//! tests/ai/corpPolicy.test.ts. Keep action selection separate from the
//! physical state checks. No action is identified by localized text.
use super::office::*;
use trace7_rules::observation::OfferKind;
use trace7_rules::{Kind, id};

fn office(items: &[(&str, u16)]) -> Office {
    let mut t = Office::new();
    t.own = pool(items);
    t
}

#[test]
fn hansei_draws_a_spare_and_keeps_the_agenda_in_hand() {
    let mut t = office(&[("hansei_review", 3), ("send_a_message", 3)]);
    let review = t.add("hansei_review");
    let agenda = t.add("send_a_message");
    let spare = t.top("urtica_cipher");
    t.game.corp.clicks = 2;
    t.game.corp.credits = 7;
    assert_eq!(t.act().kind, "draw");
    let expected = t.handle(review);
    assert_eq!(t.act().card, expected);
    assert!(t.game.corp.discard.iter().any(|p| p.uid == spare));
    assert!(t.in_hq(agenda));
}

#[test]
fn planogram_preferences_resolve_both_the_normal_and_scarce_decks() {
    for scarce in [false, true] {
        let mut t = office(&[("predictive_planogram", 3), ("send_a_message", 3)]);
        let op = t.add("predictive_planogram");
        t.add("send_a_message");
        t.game.corp.credits = 9;
        if scarce {
            t.game.corp.deck.truncate(2);
            t.game.runner.tags = 1;
        }
        let expected = t.handle(op);
        assert_eq!(t.act().card, expected);
        assert_eq!(t.game.corp.credits, if scarce { 12 } else { 9 });
        assert_eq!(t.game.corp.hand.len(), if scarce { 1 } else { 4 });
    }
}

#[test]
fn holo_man_installs_advances_and_scores_before_turn_end() {
    let mut t = office(&[("the_holo_man", 2), ("off_the_books", 3)]);
    t.game.corp.clicks = 3;
    t.game.corp.credits = 6;
    let tool = t.live("the_holo_man", "new");
    let doc = t.add("off_the_books");
    assert_eq!(t.act().server, Some(t.site(tool)));
    let expected = t.handle(tool);
    assert_eq!(t.act().card, expected);
    assert_eq!(t.piece(doc).advancement, 2);
    assert_eq!(t.act().kind, "advance");
    assert_eq!(t.act().kind, "score");
    assert!(t.scored(doc));
}

#[test]
fn reinforce_hq_against_an_affordable_docklands_pass_break() {
    let mut t = office(&[
        ("send_a_message", 3),
        ("nico_campaign", 3),
        ("palisade", 3),
        ("whitespace", 3),
    ]);
    t.live("whitespace", "hq");
    t.rig("unity");
    t.rig("docklands_pass");
    t.game.corp.clicks = 1;
    t.add("send_a_message");
    let wall = t.add("palisade");
    let a = t.pick();
    assert_eq!(a.card, t.handle(wall));
    assert_eq!(a.server.as_deref(), Some("hq"));
}

#[test]
fn one_tag_funds_mindscaping_before_the_tag_spending_operation() {
    let mut t = office(&[("mindscaping", 2), ("end_of_the_line", 3)]);
    for _ in 0..4 {
        t.add("sure_gamble");
    }
    t.game.runner.tags = 1;
    t.game.corp.credits = 5;
    t.game.corp.clicks = 2;
    t.add("end_of_the_line");
    t.add("mindscaping");
    assert_eq!(t.act().id, Some(id("mindscaping").unwrap()));
    assert_eq!(t.game.runner.hand.len(), 3);
    assert_eq!(t.pick().id, Some(id("end_of_the_line").unwrap()));
}

#[test]
fn private_hand_order_spreads_a_face_down_agenda_among_three_new_remotes() {
    let list = [("off_the_books", 3), ("urtica_cipher", 3), ("byte", 3)];
    let mut positions = std::collections::BTreeSet::new();
    for (a, _) in list {
        for (b, _) in list.into_iter().filter(|&(n, _)| n != a) {
            let mut t = office(&list);
            let (c, _) = list.into_iter().find(|&(n, _)| n != a && n != b).unwrap();
            for card in [a, b, c] {
                t.add(card);
            }
            t.game.corp.clicks = 3;
            let actions = [t.act(), t.act(), t.act()];
            assert!(actions.iter().all(|a| a.server.as_deref() == Some("new")));
            positions.insert(
                actions
                    .iter()
                    .position(|a| a.id == Some(id("off_the_books").unwrap()))
                    .unwrap(),
            );
        }
    }
    assert_eq!(positions.into_iter().collect::<Vec<_>>(), [0, 1, 2]);
}

fn flood(discount: bool) -> Office {
    let mut t = office(&[
        ("send_a_message", 3),
        ("spin_doctor", 3),
        ("palisade", 3),
        ("flood_the_market", 2),
    ]);
    for i in 0..if discount { 5 } else { 4 } {
        let root = if i == 0 && discount {
            t.live("synchrocyclotron", "new")
        } else {
            t.put("spin_doctor", "new")
        };
        let site = t.site(root);
        t.put("palisade", &site);
    }
    t
}

#[test]
fn flood_counts_the_scoring_server_too_when_finishing_a_five_advance_agenda() {
    let mut t = flood(false);
    let wall = t.put("palisade", "new");
    let target = t.add("send_a_message");
    t.add("flood_the_market");
    t.game.corp.clicks = 3;
    t.game.corp.credits = 3;
    assert_eq!(t.act().server, Some(t.site(wall)));
    assert_eq!(t.act().id, Some(id("flood_the_market").unwrap()));
    assert_eq!(t.piece(target).advancement, 5);
    assert_eq!(t.act().kind, "score");
    assert!(t.scored(target));
}

#[test]
fn a_recovered_flood_cannot_count_the_same_double_discount_twice() {
    let mut t = flood(true);
    t.add("send_a_message");
    t.add("flood_the_market");
    t.game.corp.clicks = 2;
    assert_eq!(t.pick().id, Some(id("send_a_message").unwrap()));
    t.game.this_turn.played_double = Some(t.game.serial);
    assert_ne!(t.pick().id, Some(id("send_a_message").unwrap()));
}

#[test]
fn teia_declines_to_offer_an_unguarded_agenda_even_for_free() {
    let mut t = office(&[
        ("palisade", 2),
        ("off_the_books", 3),
        ("regolith_mining_license", 3),
    ]);
    t.identity("a_teia_ip_recovery");
    t.game.corp.clicks = 3;
    t.add("palisade");
    let target = t.add("off_the_books");
    assert_eq!(t.act().server.as_deref(), Some("new"));
    assert!(t.in_hq(target));
    assert_eq!(
        t.game
            .servers
            .iter()
            .filter(|s| s.id.starts_with("remote"))
            .count(),
        1
    );
}

#[test]
fn an_optional_fixed_install_can_defend_the_agenda_without_another_click() {
    let mut t = office(&[("palisade", 3), ("off_the_books", 3)]);
    t.identity("asa_group_security_through_vigilance");
    t.game.corp.credits = 10;
    t.game.corp.clicks = 3;
    let target = t.add("off_the_books");
    let guard = t.add("palisade");
    let handle = t.handle(target);
    t.choose(|a| a.card == handle && a.server.as_deref() == Some("new"));
    t.settle();
    assert_eq!(t.site(target), t.site(guard));
    assert_eq!(t.game.corp.clicks, 2);
}
#[test]
fn a_granted_second_scoring_lane_is_worth_a_spare_guard() {
    let mut t = office(&[("palisade", 3), ("off_the_books", 3)]);
    t.identity("a_teia_ip_recovery");
    t.game.corp.credits = 12;
    t.game.corp.clicks = 3;
    let target = t.add("off_the_books");
    let first = t.add("palisade");
    let second = t.add("palisade");
    let handle = t.handle(first);
    t.choose(|a| a.card == handle && a.server.as_deref() == Some("new"));
    t.settle();
    assert!(t.in_hq(target));
    assert_ne!(t.site(first), t.site(second));
    assert_eq!(t.game.corp.clicks, 2);
}
fn trail(own: &[(&str, u16)]) -> Office {
    let mut t = office(own);
    t.identity("nbn_reality_plus");
    t.game.runner.credits = 7;
    t.game.last_runner.successful.ensure_total(1);
    t
}

#[test]
fn reality_plus_spends_its_first_tag_income_on_the_only_relevant_breaker() {
    let mut t = trail(&[("public_trail", 3), ("retribution", 3), ("palisade", 3)]);
    t.game.corp.clicks = 2;
    t.game.corp.credits = 4;
    t.live("palisade", "new");
    t.rig("carmen");
    t.rig("docklands_pass");
    let breaker = t.rig("principia");
    let source = t.add("public_trail");
    let removal = t.add("retribution");
    let expected = t.handle(source);
    assert_eq!(t.act().card, expected);
    assert_eq!(t.game.runner.tags, 1);
    assert_eq!(t.game.corp.credits, 2);
    let expected = t.handle(removal);
    assert_eq!(t.act().card, expected);
    assert!(t.game.runner.discard.iter().any(|p| p.uid == breaker));
}

#[test]
fn remove_docklands_pass_instead_of_a_fracter_that_closes_no_route() {
    let mut t = office(&[("retribution", 3)]);
    t.identity("nbn_reality_plus");
    t.game.corp.clicks = 1;
    t.game.corp.credits = 3;
    t.game.runner.tags = 1;
    t.put("ballista", "hq");
    t.rig("principia");
    let pass = t.rig("docklands_pass");
    t.add("orbital_superiority");
    t.add("hedge_fund");
    let removal = t.add("retribution");
    let expected = t.handle(removal);
    assert_eq!(t.act().card, expected);
    assert!(t.game.runner.discard.iter().any(|p| p.uid == pass));
}

#[test]
fn public_trail_precedes_advances_for_a_tagged_orbital_score() {
    let mut t = trail(&[("orbital_superiority", 2), ("public_trail", 3)]);
    t.game.corp.clicks = 3;
    t.game.corp.credits = 6;
    for _ in 0..4 {
        t.add("sure_gamble");
    }
    let agenda = t.put("orbital_superiority", "new");
    t.game.piece_mut(agenda).unwrap().advancement = 2;
    t.put("ballista", "remote1");
    let trail = t.add("public_trail");
    let expected = t.handle(trail);
    assert_eq!(t.act().card, expected);
    assert_eq!(t.act().kind, "advance");
    assert_eq!(t.act().kind, "advance");
    assert_eq!(t.act().kind, "score");
    assert!(t.scored(agenda));
    assert!(t.game.runner.hand.is_empty());
}

#[test]
fn longevity_serum_recycles_one_agenda_and_keeps_both_defenses() {
    let mut t = office(&[("anoetic_void", 3), ("longevity_serum", 1)]);
    let serum = t.put("longevity_serum", "new");
    t.game.piece_mut(serum).unwrap().advancement = 3;
    t.game.corp.clicks = 0;
    let gate = t.add("anoetic_void");
    let wall = t.add("palisade");
    let agendas = [t.add("sericulture_expansion"), t.add("send_a_message")];
    assert_eq!(t.act().kind, "score");
    assert!(t.in_hq(gate) && t.in_hq(wall));
    assert_eq!(
        agendas
            .iter()
            .filter(|u| t.game.corp.deck.iter().any(|p| p.uid == **u))
            .count(),
        1
    );
    assert_eq!(agendas.iter().filter(|u| t.in_hq(**u)).count(), 1);
}

#[test]
fn draw_second_expendable_card_to_fund_the_anoetic_void_stop() {
    let mut t = office(&[("anoetic_void", 3)]);
    t.live("anoetic_void", "new");
    t.live("palisade", "remote1");
    t.put("sericulture_expansion", "remote1");
    t.game.corp.clicks = 1;
    t.game.corp.credits = 6;
    t.add("hedge_fund");
    t.add("send_a_message");
    assert_eq!(t.act().kind, "draw");
    assert_eq!(
        t.game
            .corp
            .hand
            .iter()
            .filter(|p| p.id.card().kind != Kind::Agenda)
            .count(),
        2
    );
}

#[test]
fn anoetic_void_must_cover_every_realistic_repeat_run() {
    let mut t = office(&[("anoetic_void", 3)]);
    t.live("anoetic_void", "new");
    t.live("palisade", "remote1");
    t.rig("principia");
    t.game.runner.credits = 8;
    t.game.corp.clicks = 1;
    t.game.corp.credits = 9;
    let agenda = t.add("sericulture_expansion");
    for _ in 0..2 {
        t.add("hedge_fund");
    }
    assert_ne!(t.pick().card, t.handle(agenda));
    for _ in 0..2 {
        t.add("diviner");
    }
    assert_eq!(t.pick().card, t.handle(agenda));
}

#[test]
fn an_affordable_n_pot_bypass_does_not_secure_a_winning_steal() {
    let mut t = office(&[("n_pot", 3)]);
    t.live("n_pot", "new");
    t.game.corp.clicks = 1;
    let agenda = t.add("embedded_reporting");
    t.game.runner.credits = 9;
    t.game.runner.points = 4;
    assert_ne!(t.pick().card, t.handle(agenda));
    t.game.runner.credits = 0;
    assert_eq!(t.pick().card, t.handle(agenda));
}

#[test]
fn guard_archives_for_red_team_or_an_exposed_agenda() {
    let mut t = office(&[("ping", 3), ("nico_campaign", 3)]);
    for site in ["hq", "rd", "new"] {
        t.live("palisade", site);
    }
    t.game.corp.clicks = 1;
    t.add("ping");
    assert_ne!(t.pick().server.as_deref(), Some("archives"));
    let team = t.rig("red_team");
    t.game.piece_mut(team).unwrap().credits = 12;
    assert_eq!(t.pick().server.as_deref(), Some("archives"));
    let card = t.game.rig.pop().unwrap();
    t.game.runner.discard.push(card);
    let prize = t.copy("send_a_message");
    t.game.corp.discard.push(prize);
    assert_eq!(t.pick().server.as_deref(), Some("archives"));
}

#[test]
fn basic_credit_funds_hedge_fund_instead_of_opening_the_campaign() {
    let mut t = office(&[("hedge_fund", 3), ("nico_campaign", 3)]);
    let hedge = t.add("hedge_fund");
    t.add("nico_campaign");
    t.game.corp.credits = 4;
    t.game.corp.clicks = 2;
    assert_eq!(t.act().kind, "credit");
    let expected = t.handle(hedge);
    assert_eq!(t.act().card, expected);
    assert_eq!(t.game.corp.credits, 9);
}

#[test]
fn reserve_the_scoring_lane_and_install_spin_doctor_elsewhere() {
    let mut t = office(&[("spin_doctor", 3), ("send_a_message", 3)]);
    let wall = t.live("palisade", "new");
    let asset = t.add("spin_doctor");
    let agenda = t.add("send_a_message");
    t.game.corp.credits = 3;
    t.game.corp.clicks = 1;
    assert_eq!(t.act().id, Some(id("spin_doctor").unwrap()));
    assert_ne!(t.site(asset), t.site(wall));
    assert!(t.in_hq(agenda));
}

#[test]
fn apprentice_pursues_the_known_score_before_the_last_draw() {
    let mut t = office(&[("the_holo_man", 2), ("tomorrows_headline", 1)]);
    t.identity("epiphany_analytica_nations_undivided");
    t.level = 0;
    t.game.corp.deck.truncate(1);
    let holo = t.put("the_holo_man", "new");
    let asset = t.put("magistrate_revontulet", "remote1");
    let agenda = t.add("tomorrows_headline");
    t.game.corp.identity.power = 1;
    t.game.corp.clicks = 3;
    t.game.corp.credits = 7;
    assert_eq!(t.act().server, Some(t.site(holo)));
    assert!(t.game.corp.discard.iter().any(|p| p.uid == asset));
    for _ in 0..5 {
        if t.scored(agenda) {
            break;
        }
        t.act();
    }
    assert!(t.scored(agenda));
    assert_eq!(t.game.corp.deck.len(), 1);
}

#[test]
fn cheap_access_forces_a_cover_draw_only_if_rd_has_enough_cards() {
    for deck in [6, 8] {
        let mut t = Office::new();
        t.identity("haas_bioroid_precision_design");
        t.game.runner.identity.id = id("zahya_sadeghi_versatile_smuggler").unwrap();
        t.rig("docklands_pass");
        t.live("whitespace", "hq");
        for name in ["project_ingatan", "send_a_message", "offworld_office"] {
            t.add(name);
        }
        t.game.corp.credits = 9;
        t.game.corp.clicks = 3;
        t.game.runner.credits = 11;
        t.game.corp.deck.truncate(deck);
        assert_eq!(t.pick().kind == "draw", deck == 8);
    }
}

#[test]
fn reinforce_the_agenda_heavy_hq_when_both_centrals_offer_extra_accesses() {
    for runner in [
        "mercury_chrome_libertador",
        "zahya_sadeghi_versatile_smuggler",
    ] {
        let mut t = Office::new();
        t.identity("epiphany_analytica_nations_undivided");
        t.game.runner.identity.id = id(runner).unwrap();
        if runner.starts_with("zahya") {
            let twinning = t.rig("the_twinning");
            t.game.piece_mut(twinning).unwrap().power = 1;
        }
        for name in [
            "project_ingatan",
            "nanomanagement",
            "send_a_message",
            "palisade",
        ] {
            t.add(name);
        }
        t.game.corp.credits = 5;
        t.game.corp.clicks = 3;
        assert_eq!(t.pick().server.as_deref(), Some("hq"));
    }
}

#[test]
fn route_the_first_ice_to_the_central_with_the_winning_steal() {
    for (hq, rd, winning) in [
        ("send_a_message", "greenmail", "hq"),
        ("greenmail", "send_a_message", "rd"),
    ] {
        let mut t = office(&[(hq, 1), (rd, 2), ("hedge_fund", 8), ("palisade", 1)]);
        *t.own.get_mut(&id("send_a_message").unwrap()).unwrap() += 1;
        let mut stolen = t.copy("send_a_message");
        stolen.faceup = true;
        t.game.runner.points = stolen.id.card().points.unwrap();
        t.game.runner.scored.push(stolen);
        t.game.corp.deck.truncate(6);
        t.top(rd);
        t.top(rd);
        for name in [hq, "hedge_fund", "hedge_fund", "palisade"] {
            t.add(name);
        }
        let twinning = t.rig("the_twinning");
        t.game.piece_mut(twinning).unwrap().power = 1;
        t.game.corp.clicks = 1;
        t.game.corp.credits = 7;
        assert_eq!(t.pick().server.as_deref(), Some(winning));
    }
}

#[test]
fn anoetic_void_only_empties_hq_to_protect_a_score() {
    use trace7_rules::observation::{Offer, Run};
    for scoring in [false, true] {
        let mut t = Office::new();
        let gate = t.live("anoetic_void", "new");
        if scoring {
            t.put("send_a_message", "remote1");
        }
        t.add("hedge_fund");
        t.add("whitespace");
        let mut v = t.observe();
        v.phase = "choice";
        v.run = Some(Run {
            server: t.site(gate),
            ..Default::default()
        });
        v.focus = Some(trace7_rules::observation::Card {
            uid: t.handle(gate).unwrap(),
            id: Some(t.piece(gate).id),
            ..Default::default()
        });
        v.offers = [true, false]
            .map(|yes| Offer {
                kind: OfferKind::Choice,
                answer: Some(yes),
                ..Default::default()
            })
            .into();
        let offered = crate::decide(&v, &t.memory, t.context()).unwrap();
        assert_eq!(v.offers[offered.index].answer, Some(scoring));
    }
}

#[test]
fn a_caught_bluff_or_a_winning_steal_rules_out_a_fresh_one() {
    for caught in [true, false] {
        let mut t = office(&[("off_the_books", 3), ("urtica_cipher", 3), ("byte", 3)]);
        t.game.corp.clicks = 1;
        t.put("urtica_cipher", "new");
        t.put("byte", "new");
        t.add("off_the_books");
        if !caught {
            t.game.runner.points = t.game.goal - 2;
        }
        t.memory.bluff.turn = Some(t.game.turn);
        t.memory.bluff.slot = 1;
        t.memory.bluff.failed = caught;
        assert_ne!(t.pick().id, Some(id("off_the_books").unwrap()));
    }
}

// The reference changes all captions to "Decline" then reverses the menu.
// Rust's policy sees no rendered strings. Reverse the actual semantic offers
// and translate the chosen index back to the corresponding engine action.
fn reordered(t: &mut Office) {
    let menu = t.game.actions();
    let mut v = t.observe();
    v.offers.reverse();
    let next = crate::decide(&v, &t.memory, t.context()).unwrap();
    t.apply(menu[menu.len() - 1 - next.index].clone());
    t.memory = next.memory;
}

fn answer_until(t: &mut Office, done: impl Fn(&Office) -> bool, reverse: bool) {
    use trace7_rules::{Action, Phase, Side::Corp};
    for _ in 0..96 {
        if done(t) {
            return;
        }
        let menu = t.game.actions();
        if t.game.phase == Phase::Action {
            panic!("unexpected next action window {menu:?}")
        }
        if t.game.side == Corp
            && !(matches!(t.game.phase, Phase::Start | Phase::End | Phase::Response)
                && menu.contains(&Action::Continue))
        {
            if reverse {
                reordered(t)
            } else {
                t.step();
            }
        } else {
            let action = menu
                .iter()
                .find(|a| **a == Action::Continue)
                .unwrap_or(&menu[0])
                .clone();
            t.apply(action);
        }
    }
    panic!("unresolved choice {:?}", t.game.actions());
}

fn prepare_run(t: &mut Office, server: &str) {
    use trace7_rules::{Action, Side::Runner};
    t.game.active = Runner;
    t.game.side = Runner;
    t.apply(Action::Run(server.into()));
}

#[test]
fn melies_revises_its_private_guess_after_a_successful_run() {
    use trace7_rules::{
        Action, Phase,
        Side::{Corp, Runner},
        cards::Central,
    };
    let mut t = Office::new();
    t.identity("melies_u_only_the_brightest");
    t.put("palisade", "hq");
    for campus in [Central::Hq, Central::Rd] {
        t.game.corp.clicks = 0;
        t.memory.bluff.turn = Some(t.game.turn);
        t.memory.bluff.slot = 0;
        t.apply(Action::EndTurn);
        answer_until(&mut t, |p| p.game.secret_server.is_some(), false);
        assert_eq!(t.game.secret_server, Some(campus));
        assert_eq!(t.game.observe(Runner, &[]).unwrap().corp.face, 0);
        if campus == Central::Hq {
            answer_until(
                &mut t,
                |p| p.game.active == Runner && p.game.phase == Phase::Action,
                false,
            );
            t.apply(Action::Run("rd".into()));
            answer_until(
                &mut t,
                |p| p.game.phase == Phase::Action && p.game.run.is_none(),
                false,
            );
            t.game.runner.clicks = 0;
            t.apply(Action::EndTurn);
            answer_until(
                &mut t,
                |p| p.game.active == Corp && p.game.phase == Phase::Action,
                false,
            );
        }
    }
}

#[test]
fn hearts_and_minds_transfers_the_spare_ice_counter_to_complete_an_agenda() {
    use trace7_rules::{Action, Phase};
    let mut t = Office::new();
    t.live("hearts_and_minds", "new");
    let ice = t.put("pharos", "remote1");
    let agenda = t.put("offworld_office", "new");
    t.game.piece_mut(ice).unwrap().advancement = 1;
    t.game.piece_mut(agenda).unwrap().advancement = 3;
    t.game.phase = Phase::Start;
    answer_until(
        &mut t,
        |p| p.game.actions().contains(&Action::Score(agenda)),
        true,
    );
    assert_eq!(t.piece(ice).advancement, 0);
    assert_eq!(t.piece(agenda).advancement, 4);
    assert!(t.game.actions().contains(&Action::Score(agenda)));
}

#[test]
fn bigger_picture_leaves_the_last_tag_after_draining_the_runner() {
    use trace7_rules::{Action, Phase};
    let mut t = Office::new();
    let op = t.add("bigger_picture");
    t.game.runner.credits = 8;
    t.game.runner.tags = 3;
    let price = t
        .game
        .actions()
        .iter()
        .find_map(|a| match a {
            Action::Play { uid, cost } if *uid == op => Some(*cost),
            _ => None,
        })
        .unwrap();
    let expected = t.game.corp.credits - price + 8;
    t.apply(Action::Play {
        uid: op,
        cost: price,
    });
    answer_until(&mut t, |p| p.game.phase == Phase::Action, true);
    assert_eq!(t.game.runner.tags, 1);
    assert_eq!(t.game.runner.credits, 0);
    assert_eq!(t.game.corp.credits, expected);
}

#[test]
fn bran_installs_the_affordable_archives_barrier_inside_the_encounter() {
    let mut t = Office::new();
    t.live("bran_1_0", "rd");
    let wall = t.copy("palisade");
    let uid = wall.uid;
    t.game.corp.discard.push(wall);
    t.add("pharos");
    t.game.corp.credits = 3;
    prepare_run(&mut t, "rd");
    answer_until(
        &mut t,
        |p| {
            p.game
                .servers
                .iter()
                .find(|s| s.id == "rd")
                .unwrap()
                .ice
                .len()
                == 2
        },
        true,
    );
    assert_eq!(
        t.game.servers.iter().find(|s| s.id == "rd").unwrap().ice[0].uid,
        uid
    );
    assert_eq!(t.game.corp.credits, 3);
}

#[test]
fn protect_empty_hq_only_if_wake_can_still_charge() {
    for power in [0, 3] {
        let mut t = Office::new();
        let wall = t.put("palisade", "hq");
        t.add("unity");
        t.add("unity");
        let wake = t.rig("wake_implant_v2a_jrj");
        t.game.piece_mut(wake).unwrap().power = power;
        t.game.corp.credits = 4;
        prepare_run(&mut t, "hq");
        answer_until(&mut t, |p| p.game.run.is_none(), false);
        assert_eq!(t.piece(wall).rezzed, power == 0);
    }
}

#[test]
fn stage_a_funded_local_upgrade_before_exposing_the_agenda() {
    let mut t = office(&[("the_holo_man", 1), ("off_the_books", 1), ("ice_wall", 1)]);
    t.game.corp.clicks = 1;
    t.game.corp.credits = 8;
    let guard = t.put("ice_wall", "new");
    let doc = t.add("off_the_books");
    let tool = t.add("the_holo_man");
    let expected = t.handle(tool);
    assert_eq!(t.act().card, expected);
    assert_eq!(t.site(tool), t.site(guard));
    assert!(t.game.corp.hand.iter().any(|p| p.uid == doc));
    t.next_turn();
    t.turn(3);
    assert!(t.scored(doc));
}

#[test]
fn stage_a_local_upgrade_before_the_last_chance_to_use_a_top_install_grant() {
    let mut t = office(&[("the_holo_man", 1), ("kingmaking", 1), ("hedge_fund", 9)]);
    t.identity("epiphany_analytica_nations_undivided");
    let target = t.top("kingmaking");
    t.top("hedge_fund");
    let tool = t.add("the_holo_man");
    t.game.corp.identity.power = 1;
    t.game.corp.credits = 8;
    t.turn(1);
    assert!(!t.in_hq(tool));
    assert_eq!(t.game.corp.identity.power, 1);
    t.next_turn();
    t.game.this_turn.installed_hq = false;
    super::turn_assets::start(&mut t);
    t.turn(3);
    assert!(t.scored(target));
}

#[test]
fn modal_income_protects_a_live_hq_before_topping_up_the_hand() {
    use trace7_rules::Action;
    for (cash, draw) in [(6, false), (8, true)] {
        let mut t = Office::standard();
        t.put("tollbooth", "hq");
        t.live("palisade", "rd");
        t.add("send_a_message");
        let op = t.add("fully_operational");
        t.game.corp.clicks = 1;
        t.game.corp.credits = cash + 1;
        let play = t
            .game
            .actions()
            .into_iter()
            .find(|a| matches!(a, Action::Play{uid,..} if *uid==op))
            .unwrap();
        t.apply(play);
        t.settle();
        assert_eq!(t.game.corp.hand.len(), if draw { 3 } else { 1 });
        assert_eq!(t.game.corp.credits, 8);
    }
}
