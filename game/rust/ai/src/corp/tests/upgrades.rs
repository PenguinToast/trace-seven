//! Windows are driven through Corp decisions. Non-acting Runner choices
//! advance the run unless this scenario asks to exercise a jack out.
use super::{
    office::Office,
    rez_assets::{actions, window},
    turn_assets::start,
};
use trace7_rules::{
    Action, Phase,
    Side::{Corp, Runner},
    Uid,
};

pub(super) fn finish_run(
    t: &mut Office,
    jack: bool,
    mut watch: impl FnMut(&Office, &crate::Offer),
) {
    for _ in 0..80 {
        if t.game.winner.is_some() || t.game.phase == Phase::Action && t.game.run.is_none() {
            return;
        }
        if t.game.side == Corp {
            let offer = t.pick();
            watch(t, &offer);
            t.step();
        } else {
            let v = t.observe();
            let choose = |kind| v.offers.iter().position(|a| a.kind == kind);
            let i = if jack { choose("jack-out") } else { None }
                .or_else(|| choose("continue"))
                .unwrap_or_default();
            let action = t.game.actions()[i].clone();
            t.apply(action);
        }
    }
    panic!("run not resolved {:?}", t.game.actions());
}

fn raid(t: &mut Office, uid: Uid, jack: bool, watch: impl FnMut(&Office, &crate::Offer)) {
    let site = t.site(uid);
    t.game.active = Runner;
    t.game.side = Runner;
    t.game.phase = Phase::Action;
    // makeRun on the reference never charged a click.
    t.game.runner.clicks += 1;
    t.memory = Default::default();
    t.apply(Action::Run(site));
    finish_run(t, jack, watch);
}

#[test]
fn a_central_access_cap_waits_until_after_the_runner_can_jack_out() {
    for jack in [true, false] {
        let mut t = Office::standard();
        let cap = t.put("flagship", "rd");
        t.game.corp.credits = 3;
        let mut activated = None;
        raid(&mut t, cap, jack, |t, offer| {
            if offer.kind == "rez" && offer.card == t.handle(cap) {
                activated = t.observe().run.map(|r| r.phase);
            }
        });
        assert_eq!(activated, (!jack).then_some("approach-server"));
        assert_eq!(t.game.corp.credits, if jack { 3 } else { 0 });
    }
}

#[test]
fn a_post_steal_payoff_waits_until_the_agenda_is_in_reach() {
    for (jack, prize) in [(false, true), (true, true), (false, false)] {
        let mut t = Office::new();
        let gate = t.put("amaze_amusements", "new");
        let site = t.site(gate);
        t.put("palisade", &site);
        t.game.corp.credits = 1;
        if prize {
            t.put("offworld_office", &site);
        }
        let mut rezzed = false;
        raid(&mut t, gate, jack, |t, action| {
            if action.kind == "rez" {
                assert_eq!(t.observe().window, Some("approach-server"));
                rezzed = true;
            }
        });
        assert_eq!(rezzed, prize && !jack);
    }
}

fn setup(t: &mut Office, phase: Phase) {
    if t.game.combined() {
        let active = t.game.active;
        t.game.side = active;
        t.game
            .reopen_response(if active == Runner { Corp } else { Runner })
            .unwrap();
    }
    t.game.phase = phase;
    t.game.side = Corp;
    t.memory = Default::default();
    let serial = t.game.serial;
    for _ in 0..30 {
        if t.game.phase == Phase::Action || t.game.serial != serial || t.game.winner.is_some() {
            return;
        }
        if t.game.side == Corp {
            t.step();
        } else {
            t.pass();
        }
    }
    panic!("window not settled {:?}", t.game.actions());
}

#[test]
fn delay_a_terminal_toll_until_after_jack_out_then_save_the_second_stop() {
    for level in [0, 1, 2] {
        let mut t = Office::new();
        t.level = level;
        let gate = t.put("manegarm_skunkworks", "new");
        let room = t.site(gate);
        let spare = t.put("anoetic_void", &room);
        t.put("off_the_books", &room);
        t.add("hedge_fund");
        t.add("hedge_fund");
        t.game.runner.clicks = 1;
        t.game.runner.credits = 4;
        raid(&mut t, gate, true, |_, _| {});
        assert!(!t.piece(gate).rezzed);
        raid(&mut t, gate, false, |_, _| {});
        assert!(t.piece(gate).rezzed, "level {level}");
        assert!(!t.piece(spare).rezzed);
        assert!(t.game.this_turn.successful.is_empty());
    }
}

#[test]
fn tax_the_runner_before_spending_cards_to_end_the_run() {
    for bank in [4, 9] {
        let mut t = Office::new();
        let gate = t.live("anoetic_void", "new");
        let room = t.site(gate);
        let toll = t.live("manegarm_skunkworks", &room);
        t.put("off_the_books", &room);
        t.add("hedge_fund");
        t.add("palisade");
        t.game.corp.credits = 5;
        t.game.runner.clicks = 2;
        t.game.runner.credits = bank;
        t.game.active = Runner;
        t.game.side = Runner;
        t.game.phase = Phase::Action;
        t.apply(Action::Run(room));
        for _ in 0..32 {
            if t.game.run.is_none() {
                break;
            }
            if t.game.side == Corp {
                let offer = t.pick();
                if offer.trigger {
                    assert_eq!(offer.card, t.handle(toll));
                }
                t.step();
            } else {
                let v = t.observe();
                let i = v
                    .offers
                    .iter()
                    .position(|a| a.kind == "continue" || a.mode.as_deref() == Some("pay"))
                    .unwrap_or_default();
                let action = t.game.actions()[i].clone();
                t.apply(action);
            }
        }
        assert!(t.game.run.is_none());
        assert!(t.game.this_turn.successful.is_empty());
        assert_eq!(t.game.corp.credits, if bank < 5 { 5 } else { 3 });
        assert_eq!(t.game.runner.credits, 4);
    }
}

#[test]
fn require_two_expendable_cards_and_the_activation_budget_before_revealing_the_gate() {
    for (spare, bank) in [(false, 30), (true, 1), (true, 2)] {
        let mut t = Office::new();
        let gate = t.put("anoetic_void", "new");
        let room = t.site(gate);
        let target = t.put("off_the_books", &room);
        let keep = t.add("send_a_message");
        t.add("hedge_fund");
        t.game.corp.credits = bank;
        if spare {
            t.add("palisade");
        }
        if !spare || bank < 2 {
            window(&mut t, &room, "approach-server");
            assert!(!t.piece(gate).rezzed);
        } else {
            raid(&mut t, gate, false, |_, _| {});
            assert!(t.piece(gate).rezzed);
            assert_eq!(t.game.corp.credits, 0);
            assert_eq!(
                t.game.corp.hand.iter().map(|p| p.uid).collect::<Vec<_>>(),
                [keep]
            );
            assert_eq!(t.site(target), room);
        }
    }
}

#[test]
fn wait_for_an_iced_start_then_spread_the_toll_over_the_two_layers() {
    let mut t = Office::new();
    let gate = t.put("cayambe_grid", "new");
    let room = t.site(gate);
    start(&mut t);
    assert!(!t.piece(gate).rezzed);
    let a = t.put("palisade", &room);
    let b = t.put("palisade", &room);
    setup(&mut t, Phase::Response);
    assert!(!t.piece(gate).rezzed);
    t.game.phase = Phase::Response;
    t.game.combine().unwrap();
    start(&mut t);
    assert!(t.piece(gate).rezzed);
    t.next_turn();
    start(&mut t);
    assert_eq!(t.piece(a).advancement, 1);
    assert_eq!(t.piece(b).advancement, 1);
}

#[test]
fn fund_the_wall_before_the_approach_trigger_with_an_empty_pool() {
    let mut t = Office::new();
    let gate = t.put("mitra_aman", "new");
    let room = t.site(gate);
    let wall = t.put("palisade", &room);
    t.put("off_the_books", &room);
    t.game.corp.credits = 0;
    raid(&mut t, gate, false, |_, _| {});
    assert!(t.game.corp.discard.iter().any(|p| p.uid == gate));
    assert!(t.piece(wall).rezzed);
    assert!(t.game.this_turn.successful.is_empty());
}

#[test]
fn include_the_local_discount_when_the_wall_would_be_out_of_reach() {
    for bank in [2, 3] {
        let mut t = Office::new();
        let gate = t.put("vovo_ozetti", "new");
        let room = t.site(gate);
        let wall = t.put("palisade", &room);
        t.put("off_the_books", &room);
        t.game.corp.credits = bank;
        raid(&mut t, gate, false, |_, _| {});
        assert!(t.piece(gate).rezzed && t.piece(wall).rezzed);
        assert_eq!(t.game.corp.credits, bank - 2);
    }
}

#[test]
fn spend_the_matching_hq_title_to_defend_a_remote() {
    let mut t = Office::new();
    let gate = t.put("perfect_recall", "hq");
    let target = t.put("off_the_books", "new");
    let room = t.site(target);
    t.add("off_the_books");
    t.add("send_a_message");
    raid(&mut t, target, false, |_, _| {});
    assert!(t.piece(gate).rezzed);
    assert_eq!(t.piece(gate).power, 0);
    assert_eq!(t.site(target), room);
}

#[test]
fn a_single_paid_access_buys_damage_even_when_the_tag_has_no_follow_up() {
    use trace7_rules::cards::combat::AccessSite;
    let id = trace7_rules::id("prisec").unwrap();
    let d = crate::definition(id).unwrap();
    assert_eq!(d.access_damage_price(), Some(2));
    assert_eq!(d.access_tags().unwrap().tags, 1);
    assert_eq!(d.access_damage(AccessSite::Rd, 2, 0), 0);
    for cash in [1, 2] {
        let mut t = Office::standard();
        let card = t.put("prisec", "new");
        t.game.runner.tags = 1;
        t.game.corp.credits = cash;
        let funded = cash == 2;
        assert_eq!(
            d.access_damage(AccessSite::Installed, cash.into(), 0),
            i64::from(funded)
        );
        raid(&mut t, card, false, |_, _| {});
        assert_eq!(t.game.winner, funded.then_some(Corp));
        assert_eq!(t.game.runner.tags, if funded { 2 } else { 1 });
        assert_eq!(t.game.corp.credits, if funded { 0 } else { cash });
    }
}

#[test]
fn distinguish_a_facedown_ambush_from_damage_requiring_a_rez() {
    for (name, expected) in [("mr_hendrik", false), ("angelique_garza_correa", true)] {
        let mut t = Office::new();
        let card = t.put(name, "new");
        t.add("sure_gamble");
        t.add("sure_gamble");
        t.game.runner.clicks = 0;
        t.game.corp.credits = 2;
        let mut shown = false;
        raid(&mut t, card, false, |t, _| {
            shown |= t.game.piece(card).is_some_and(|p| p.rezzed)
        });
        assert_eq!(shown, expected);
        assert_eq!(t.game.corp.credits, 0);
        assert_eq!(t.game.runner.hand.len(), usize::from(!shown));
    }
}

#[test]
fn trash_the_already_rezzed_breakable_wall_to_end_the_run() {
    for constructed in [false, true] {
        let mut t = Office::new();
        if constructed {
            t.identity("haas_bioroid_precision_design");
        }
        t.game.goal = 7;
        let gate = t.put("zato_city_grid", "new");
        let room = t.site(gate);
        let wall = t.live("palisade", &room);
        t.rig("cleaver");
        t.put("off_the_books", &room);
        raid(&mut t, gate, false, |t, offer| {
            if constructed && offer.kind == "rez" && offer.card == t.handle(gate) {
                let v = t.observe();
                assert_eq!(v.window, Some("initiation"));
                assert!(trace7_rules::priority::smart_stop(
                    &t.game,
                    Corp,
                    trace7_rules::priority::PaidWindow::Initiation,
                    &t.game.actions()
                ));
            }
        });
        assert!(t.piece(gate).rezzed);
        assert!(t.game.corp.discard.iter().any(|p| p.uid == wall));
        assert!(t.game.this_turn.successful.is_empty());
    }
}

#[test]
fn keep_the_wall_budget_after_buying_two_run_tolls() {
    let mut t = Office::new();
    let gate = t.put("reduced_service", "new");
    let room = t.site(gate);
    t.put("off_the_books", &room);
    let wall = t.put("palisade", &room);
    t.game.corp.credits = 5;
    setup(&mut t, Phase::End);
    assert_eq!(t.piece(gate).power, 2);
    let bank = t.game.runner.credits;
    raid(&mut t, gate, false, |_, _| {});
    assert_eq!(t.game.runner.credits, bank - 4);
    assert!(t.piece(wall).rezzed && t.game.this_turn.successful.is_empty());
}

#[test]
fn bank_a_counter_on_score_and_spend_only_at_the_server_approach() {
    let mut t = Office::new();
    let gate = t.put("the_red_room", "hq");
    let first = t.put("off_the_books", "new");
    setup(&mut t, Phase::Response);
    assert!(!t.piece(gate).rezzed);
    t.game.piece_mut(first).unwrap().advancement = 3;
    setup(&mut t, Phase::Response);
    assert_eq!(t.piece(gate).power, 1);
    let second = t.put("off_the_books", "new");
    let mut spent = None;
    raid(&mut t, second, false, |t, a| {
        if a.card == t.handle(gate) {
            spent = t.observe().window;
        }
    });
    assert_eq!(spent, Some("approach-server"));
    assert_eq!(t.piece(gate).power, 0);
    assert!(t.game.this_turn.successful.is_empty());
}

#[test]
fn bank_the_temporary_discount_after_a_steal_elsewhere() {
    let mut t = Office::new();
    let machine = t.put("hype_machine", "new");
    let target = t.put("off_the_books", "new");
    t.game.active = Runner;
    setup(&mut t, Phase::End);
    assert!(!t.piece(machine).rezzed);
    raid(&mut t, target, false, |_, _| {});
    assert!(t.game.runner.scored.iter().any(|p| p.uid == target));
    t.game.corp.credits = 0;
    setup(&mut t, Phase::End);
    assert!(t.piece(machine).rezzed);
}

#[test]
fn prepare_only_the_grid_in_the_room_that_will_be_filled() {
    let mut t = Office::new();
    let grid = t.put("tranquility_home_grid", "new");
    let room = t.site(grid);
    let spare = t.put("tranquility_home_grid", "new");
    t.live("palisade", &room);
    t.next_turn();
    t.game.corp.credits = 5;
    let target = t.add("off_the_books");
    actions(&mut t, 1);
    assert_eq!(t.site(target), room);
    assert!(t.piece(grid).rezzed && !t.piece(spare).rezzed);
    assert_eq!(t.game.corp.credits, 6);
}

#[test]
fn the_same_agenda_guard_waits_reveals_or_stays_hidden_according_to_its_effect() {
    for (name, expected) in [
        ("red_herrings", true),
        ("strongbox", true),
        ("malapert_data_vault", false),
        ("sansan_city_grid", false),
        ("prisec", false),
    ] {
        let mut t = Office::standard();
        let upgrade = t.put(name, "new");
        let site = t.site(upgrade);
        t.put("off_the_books", &site);
        let cash = t.game.corp.credits;
        window(&mut t, &site, "approach-server");
        assert_eq!(t.piece(upgrade).rezzed, expected, "{name}");
        let paid = if expected {
            t.piece(upgrade).id.card().cost.unwrap()
        } else {
            0
        };
        assert_eq!(t.game.corp.credits, cash - paid, "{name}");
    }
}

#[test]
fn preserve_a_second_steal_tax_after_the_first_has_already_priced_out_the_runner() {
    for cash in [4, 5] {
        let mut t = Office::standard();
        let tax = t.live("red_herrings", "new");
        let site = t.site(tax);
        let other = t.put("strongbox", &site);
        t.put("project_atlas", &site);
        t.game.runner.credits = cash;
        window(&mut t, &site, "approach-server");
        assert_eq!(t.piece(other).rezzed, cash >= 5, "{cash}");
    }
}

#[test]
fn a_success_reaction_needs_no_prize_but_does_require_an_actual_success() {
    for blocked in [false, true] {
        let mut t = Office::standard();
        t.add("sure_gamble");
        let source = t.put("hokusai_grid", "hq");
        if blocked {
            t.live("flagship", "hq");
        }
        window(&mut t, "hq", "approach-server");
        assert_eq!(t.piece(source).rezzed, !blocked);
    }
}

#[test]
fn a_defense_eligible_only_at_low_runner_resources_uses_its_live_predicate() {
    for (credits, grip, expected) in [(6, 2, false), (5, 2, true), (6, 1, true)] {
        let mut t = Office::standard();
        let source = t.put("nihongai_grid", "rd");
        t.game.runner.credits = credits;
        for _ in 0..grip {
            t.add("sure_gamble");
        }
        window(&mut t, "rd", "approach-server");
        assert_eq!(t.piece(source).rezzed, expected);
    }
}

#[test]
fn an_access_threat_with_a_free_rez_still_has_to_pay_for_damage() {
    for bank in [1, 2] {
        let mut t = Office::standard();
        let source = t.put("angelique_garza_correa", "new");
        let site = t.site(source);
        t.game.corp.credits = bank;
        window(&mut t, &site, "approach-server");
        assert_eq!(t.piece(source).rezzed, bank >= 2);
        assert_eq!(t.game.winner, (bank >= 2).then_some(Corp));
    }
}

#[test]
fn bank_local_score_triggers_only_at_the_server_that_scores() {
    for print in [
        "djupstad_grid",
        "perfect_recall",
        "malapert_data_vault",
        "tucana",
    ] {
        let mut t = Office::standard();
        t.game.corp.credits = 15;
        t.add("sure_gamble");
        t.top("hedge_fund");
        t.top("ice_wall");
        let other = t.put(print, "new");
        let local = t.put(print, "new");
        let site = t.site(local);
        let agenda = t.put("off_the_books", &site);
        t.game.piece_mut(agenda).unwrap().advancement = 3;
        assert_eq!(t.pick().card, t.handle(local), "{print}");
        setup(&mut t, Phase::Response);
        assert!(t.piece(local).rezzed && !t.piece(other).rezzed, "{print}");
        assert!(t.scored(agenda));
    }
}

#[test]
fn score_search_finds_a_useful_card_without_a_current_kill() {
    let mut t = Office::standard();
    t.game.corp.credits = 11;
    let vault = t.put("malapert_data_vault", "new");
    let site = t.site(vault);
    let agenda = t.put("off_the_books", &site);
    t.game.piece_mut(agenda).unwrap().advancement = 3;
    t.game.corp.deck.clear();
    let recycle = t.top("spin_doctor");
    t.top("hedge_fund");
    t.top("cultivate");
    setup(&mut t, Phase::Response);
    assert!(t.scored(agenda));
    assert!(t.in_hq(recycle));
}

#[test]
fn ignore_an_optional_score_trigger_when_scoring_wins_immediately() {
    let mut t = Office::standard();
    t.game.corp.points = t.game.goal - 1;
    let grid = t.put("djupstad_grid", "new");
    let site = t.site(grid);
    let agenda = t.put("off_the_books", &site);
    t.game.piece_mut(agenda).unwrap().advancement = 3;
    assert_eq!(t.pick().kind, "score");
}

#[test]
fn price_success_damage_and_contests_where_they_defend_a_prize() {
    use crate::{Seat, printed, rules};
    let mut t = Office::standard();
    t.game.corp.credits = 10;
    t.game.runner.credits = 12;
    t.add("priority_requisition");
    t.add("hokusai_grid");
    t.add("caprice_nisei");
    let gate = t.live("pup", "new");
    let room = t.site(gate);
    let price = |t: &Office, name: &str, site: &str| {
        let v = t.observe();
        let seat = Seat::new(&v, &t.memory, t.context());
        let a = v.offers.iter().find(|a| {
            a.kind == "play"
                && a.id == Some(trace7_rules::id(name).unwrap())
                && a.server.as_deref() == Some(site)
        });
        a.map_or(0, |a| {
            seat.corp_play(a, printed(a).unwrap(), rules(a).unwrap())
        })
    };
    assert!(price(&t, "hokusai_grid", "hq") > price(&t, "hokusai_grid", &room));
    assert!(price(&t, "caprice_nisei", &room) > price(&t, "hokusai_grid", &room));
    assert_eq!(price(&t, "caprice_nisei", "hq"), 0);
    t.put("sansan_city_grid", "hq");
    assert_eq!(price(&t, "hokusai_grid", "hq"), 0);
    t.put("caprice_nisei", "rd");
    assert_eq!(price(&t, "caprice_nisei", &room), 0);
}

#[test]
fn use_a_local_steal_price_or_funded_trace_to_cover_exposed_hq() {
    for name in ["red_herrings", "ash_2x3zb9cy"] {
        let mut t = Office::new();
        t.game.corp.credits = 14;
        t.game.corp.clicks = 1;
        t.game.runner.credits = 1;
        t.game.runner.points = t.game.goal - 1;
        let support = t.add(name);
        assert_ne!(t.pick().server.as_deref(), Some("hq"));
        t.add("send_a_message");
        let handle = t.handle(support);
        assert_eq!(t.act().card, handle, "{name}");
        assert_eq!(t.site(support), "hq");
    }
}
