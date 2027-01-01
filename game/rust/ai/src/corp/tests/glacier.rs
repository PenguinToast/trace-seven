//! tests/ai/glacierPlan.test.ts. Re-evaluate the live offer when only
//! remaining money, clicks or a defense changes.
use super::office::Office;
use trace7_rules::{
    Action, Phase,
    Side::{Corp, Runner},
    id,
};

fn board() -> Office {
    let mut t = Office::listed(&[("sure_gamble", 8)]);
    t.identity("jinteki_replicating_perfection");
    t.game.corp.credits = 14;
    t.game.runner.credits = 8;
    t.live("maskirovka", "rd");
    t.live("lotus_field", "hq");
    t.add("nisei_mk_ii");
    t
}
fn card(t: &Office) -> Option<&'static str> {
    t.pick().id.map(|p| p.name())
}
fn site(t: &Office) -> String {
    t.pick().server.unwrap_or_default()
}
fn clear(t: &mut Office, name: &str) {
    let rows = std::mem::take(&mut t.game.server_mut(name).unwrap().ice);
    t.game.corp.discard.extend(rows);
}
fn remote(t: &mut Office, ice: &str) -> String {
    let gate = t.live(ice, "new");
    t.site(gate)
}

// glacierPlan:25
#[test]
fn a_protected_income_remote_can_give_way_to_a_score_and_prioritize_the_winning_agenda() {
    let mut t = board();
    let room = remote(&mut t, "lotus_field");
    t.live("sundew", &room);
    t.add("the_future_perfect");
    assert_eq!(site(&t), room);
    assert_eq!(card(&t), Some("nisei_mk_ii"));
    t.game.corp.points = t.game.goal - 3;
    assert_eq!(card(&t), Some("the_future_perfect"));
}

// glacierPlan:37
#[test]
fn reserve_clicks_and_advancement_credits_for_the_following_turn() {
    let mut t = board();
    let room = remote(&mut t, "lotus_field");
    t.add("hedge_fund");
    t.game.corp.clicks = 1;
    assert_ne!(card(&t), Some("nisei_mk_ii"));
    t.game.corp.clicks = 3;
    t.game.corp.credits = 5;
    assert_eq!(card(&t), Some("hedge_fund"));
    t.game.corp.clicks = 2;
    t.game.corp.credits = 9;
    assert_eq!(site(&t), room);
}

// glacierPlan:51
#[test]
fn a_single_passable_bioroid_needs_a_funded_second_stop_before_installing() {
    let mut t = board();
    let room = remote(&mut t, "eli_1_0");
    t.add("caprice_nisei");
    assert_eq!(card(&t), Some("caprice_nisei"));
    t.put("caprice_nisei", &room);
    t.game.corp.clicks = 2;
    assert_eq!(card(&t), Some("nisei_mk_ii"));
}

// glacierPlan:61
#[test]
fn the_trace_defense_needs_to_beat_the_runner_after_advancement() {
    let mut t = board();
    let room = remote(&mut t, "eli_1_0");
    t.put("ash_2x3zb9cy", &room);
    t.game.runner.credits = 20;
    assert_ne!(card(&t), Some("nisei_mk_ii"));
    t.game.runner.credits = 4;
    assert_eq!(card(&t), Some("nisei_mk_ii"));
}

// glacierPlan:71
#[test]
fn a_scored_stop_forces_the_runner_to_repeat_the_bioroid_after_a_central() {
    let mut t = board();
    let room = remote(&mut t, "eli_1_0");
    let mut scored = t.copy("nisei_mk_ii");
    scored.faceup = true;
    scored.agenda = 1;
    t.game.corp.scored.push(scored);
    t.game.corp.points = 2;
    assert_eq!(site(&t), room);
    t.game.corp.scored[0].agenda = 0;
    assert_ne!(card(&t), Some("nisei_mk_ii"));
}

// glacierPlan:82
#[test]
fn a_flooded_hand_needs_the_first_stop_on_each_route_to_hq() {
    let mut t = board();
    clear(&mut t, "hq");
    clear(&mut t, "rd");
    t.add("the_future_perfect");
    t.add("quandary");
    t.game.corp.clicks = 1;
    assert_eq!(site(&t), "hq");
    t.live("lotus_field", "hq");
    t.rig("sneakdoor_beta");
    assert_eq!(site(&t), "archives");
    let removed = t.game.rig.remove(0);
    t.game.runner.discard.push(removed);
    assert_eq!(site(&t), "rd");
}

// glacierPlan:96
#[test]
fn a_full_hand_can_fund_the_first_stop_before_installing_ice() {
    let mut t = board();
    clear(&mut t, "hq");
    clear(&mut t, "rd");
    t.game.corp.credits = 5;
    for print in [
        "celebrity_gift",
        "sundew",
        "sundew",
        "dna_tracker",
        "breached_dome",
    ] {
        t.add(print);
    }
    assert_eq!(card(&t), Some("celebrity_gift"));
    t.act();
    assert_eq!(t.game.corp.credits, 12);
}

// glacierPlan:104
#[test]
fn cover_a_new_remote_only_if_the_last_hq_agenda_can_move_behind_the_ice_now() {
    let mut t = board();
    clear(&mut t, "hq");
    t.add("ice_wall");
    assert_eq!(site(&t), "new");
    t.game.corp.clicks = 2;
    assert_eq!(site(&t), "hq");
    t.game.corp.clicks = 3;
    t.add("the_future_perfect");
    assert_eq!(site(&t), "hq");
}

// glacierPlan:116
#[test]
fn postpone_the_asset_rez_to_retain_the_last_credits_for_hq() {
    let mut t = board();
    clear(&mut t, "hq");
    t.put("lotus_field", "hq");
    let team = t.put("team_sponsorship", "new");
    t.game.phase = Phase::Response;
    t.game.corp.credits = 5;
    assert_eq!(t.pick().kind, "continue");
    t.game.corp.credits += 1;
    assert_eq!(t.pick().card, t.handle(team));
}

// glacierPlan:133
#[test]
fn a_payable_steal_fee_plus_a_little_damage_does_not_stop_a_well_funded_runner() {
    let mut t = board();
    let hq = std::mem::take(&mut t.game.corp.hand);
    t.game.corp.discard.extend(hq);
    let room = remote(&mut t, "komainu");
    t.add("napd_contract");
    t.game.runner.credits = 17;
    for _ in 0..5 {
        t.add("sure_gamble");
    }
    t.rig("mimic");
    assert_ne!(card(&t), Some("napd_contract"));
    t.live("lotus_field", &room);
    assert_eq!(card(&t), Some("napd_contract"));
}

// glacierPlan:146
#[test]
fn spend_the_psi_reserve_only_if_the_innermost_ice_cannot_stop_the_current_run() {
    for bypass in [false, true] {
        let mut t = board();
        t.game.active = Runner;
        t.game.side = Runner;
        t.game.phase = Phase::Action;
        let ice = t.put("lotus_field", "new");
        let room = t.site(ice);
        let caprice = t.put("caprice_nisei", &room);
        let agenda = t.put("the_future_perfect", &room);
        t.game.piece_mut(agenda).unwrap().advancement = 2;
        t.game.corp.credits = 8;
        // The reference starts after declaring a legal target and before
        // deciding whether to rez the innermost ice.
        t.game.this_turn.ran.push("archives".into());
        t.apply(Action::Run(room));
        for _ in 0..20 {
            if t.game.side == Corp
                && t.game
                    .actions()
                    .iter()
                    .any(|a| matches!(a,Action::Rez{uid,..} if *uid==ice))
            {
                break;
            }
            t.pass();
        }
        let mut v = t.observe();
        assert_eq!(v.side, Corp);
        if bypass {
            v.run.as_mut().unwrap().source = Some(id("inside_job").unwrap());
        }
        let choice = crate::decide(&v, &t.memory, t.context()).unwrap();
        assert_eq!(
            v.offers[choice.index].card,
            t.handle(if bypass { caprice } else { ice })
        );
    }
}

// glacierPlan:167
#[test]
fn a_contested_six_advance_finish_needs_an_exhausted_stack_and_the_full_reserve() {
    let mut t = Office::listed(&[("sure_gamble", 8)]);
    t.game.turn = 30;
    t.game.corp.clicks = 1;
    t.game.corp.credits = 29;
    let gate = t.put("wall_of_static", "new");
    t.rig("corroder");
    let target = t.add("mandatory_upgrades");
    for _ in 0..3 {
        t.add("punitive_counterstrike");
    }
    t.game.corp.points = t.game.goal - 2;
    assert_ne!(t.pick().card, t.handle(target));
    t.game.runner.deck.clear();
    t.game.corp.credits -= 1;
    assert_ne!(t.pick().card, t.handle(target));
    t.game.corp.credits += 1;
    t.game.corp.points -= 1;
    assert_ne!(t.pick().card, t.handle(target));
    t.game.corp.points += 1;
    t.turn(1);
    assert_eq!(t.site(target), t.site(gate));
    t.next_turn();
    t.turn(3);
    assert_eq!(t.piece(target).advancement, 3);
    t.next_turn();
    t.turn(3);
    assert_eq!(t.game.winner, Some(Corp));
    assert!(t.scored(target));
}

#[test]
fn save_a_scored_stop_until_a_prize_is_at_risk_and_other_defenses_are_past() {
    for (site, needed, spend) in [
        ("remote", 4, true),
        ("hq", 2, false),
        ("rd", 4, false),
        ("rd", 2, true),
    ] {
        let mut t = Office::new();
        let mut stop = t.copy("nisei_mk_ii");
        stop.faceup = true;
        stop.agenda = 1;
        let uid = stop.uid;
        t.game.corp.scored.push(stop);
        let prize = t.put("project_atlas", "new");
        t.game.active = Runner;
        t.game.side = Runner;
        t.game.runner.points = t.game.goal - needed;
        let target = if site == "remote" {
            t.site(prize)
        } else {
            site.into()
        };
        t.apply(Action::Run(target));
        t.pass();
        assert_eq!(t.pick().kind, "continue");
        for _ in 0..12 {
            if t.game.side == Corp && t.game.window() == Some("approach-server") {
                break;
            }
            t.pass();
        }
        assert_eq!(t.game.window(), Some("approach-server"));
        if spend {
            assert_eq!(t.step().card, t.handle(uid));
            assert_eq!(t.piece(uid).agenda, 0);
            assert!(t.game.run.is_none());
        } else {
            assert_eq!(t.pick().kind, "continue");
        }
    }
}

#[test]
fn access_restriction_can_complete_a_scoring_remote_without_an_identity_tax() {
    let mut t = board();
    t.identity("the_syndicate_profit_over_principle");
    let room = remote(&mut t, "eli_1_0");
    t.add("ash_2x3zb9cy");
    t.game.runner.credits = 4;
    assert_eq!(site(&t), room);
    assert_eq!(card(&t), Some("ash_2x3zb9cy"));
    t.act();
    assert_eq!(card(&t), Some("nisei_mk_ii"));
}
