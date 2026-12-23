//! Scoring plans for earlier printed sets using the same seat observations.
use super::office::*;
use trace7_rules::{Phase, Side::Corp, Uid};

fn discard(t: &mut Office, print: &str) -> Uid {
    let p = t.copy(print);
    let uid = p.uid;
    t.game.corp.discard.push(p);
    uid
}

fn turn(t: &mut Office, clicks: u8) {
    // The reference constructs a fresh pilot for each separate turn.
    t.memory = Default::default();
    t.turn(clicks)
}

#[test]
fn vanity_can_stay_concealed_until_two_full_scoring_turns_are_affordable() {
    let mut t = Office::standard();
    let field = t.put("lotus_field", "new");
    let doc = t.add("vanity_project");
    t.game.corp.credits = 6;
    turn(&mut t, 1);
    assert!(t.in_hq(doc));
    t.game.corp.credits = 12;
    turn(&mut t, 1);
    assert_eq!(t.site(doc), t.site(field));
    assert_eq!(t.piece(doc).advancement, 0);
    t.next_turn();
    turn(&mut t, 3);
    assert_eq!(t.piece(doc).advancement, 3);
    t.next_turn();
    turn(&mut t, 3);
    assert!(t.scored(doc));
}

#[test]
fn break_a_marilyn_stalemate_with_lethal_philotic_in_another_remote() {
    let mut t = Office::standard();
    t.identity("jinteki_potential_unleashed");
    t.game.turn = 35;
    t.game.corp.credits = 40;
    t.game.corp.deck.truncate(2);
    for name in ["house_of_knives", "nisei_mk_ii", "nisei_mk_ii"] {
        let mut p = t.copy(name);
        p.faceup = true;
        t.game.runner.points += p.id.card().points.unwrap();
        t.game.runner.scored.push(p);
    }
    t.add("diesel");
    let campaign = t.live("marilyn_campaign", "new");
    t.add("paper_trail");
    let prize = t.add("philotic_entanglement");
    t.add("marilyn_campaign");
    turn(&mut t, 3);
    assert_ne!(t.site(prize), t.site(campaign));
    assert_eq!(t.piece(prize).advancement, 0);
    t.next_turn();
    turn(&mut t, 3);
    assert_eq!(t.game.winner, Some(Corp));
    assert!(t.scored(prize));
}

#[test]
fn biotic_then_astros_own_counter_fund_consecutive_scores() {
    let mut t = Office::standard();
    t.game.corp.credits = 9;
    t.add("biotic_labor");
    let astro = t.add("astroscript_pilot_program");
    turn(&mut t, 3);
    assert!(t.scored(astro));
    assert_eq!(t.piece(astro).agenda, 1);
    let next = t.add("project_beale");
    turn(&mut t, 3);
    assert!(t.scored(next));
    assert_eq!(t.piece(astro).agenda, 0);
}

#[test]
fn sansan_applies_once_at_its_actual_server_and_only_needs_one_rez() {
    for active in [false, true] {
        let mut t = Office::standard();
        let grid = if active {
            t.live("sansan_city_grid", "new")
        } else {
            t.put("sansan_city_grid", "new")
        };
        t.game.corp.credits = if active { 2 } else { 8 };
        let agenda = t.add("project_atlas");
        turn(&mut t, 3);
        assert!(t.piece(grid).rezzed);
        assert!(t.scored(agenda));
        assert_eq!(t.game.corp.credits, 0);
    }
}

#[test]
fn trick_of_light_moves_saved_advances_and_psychographics_overadvances_beale() {
    let mut t = Office::standard();
    let wall = t.put("ice_wall", "rd");
    t.game.piece_mut(wall).unwrap().advancement = 2;
    t.add("trick_of_light");
    let atlas = t.add("project_atlas");
    turn(&mut t, 3);
    assert!(t.scored(atlas));
    assert_eq!(t.piece(wall).advancement, 0);
    let mut t = Office::standard();
    t.game.runner.tags = 5;
    t.add("psychographics");
    let beale = t.add("project_beale");
    turn(&mut t, 2);
    assert!(t.scored(beale));
    assert_eq!(t.piece(beale).agenda, 1);
}

#[test]
fn jackson_recovers_the_agenda_from_archives_instead_of_emptying_rd() {
    let mut t = Office::standard();
    let jackson = t.put("jackson_howard", "new");
    for _ in 0..3 {
        discard(&mut t, "hedge_fund");
    }
    let agenda = discard(&mut t, "priority_requisition");
    t.game.corp.deck.truncate(2);
    t.game.corp.clicks = 0;
    for _ in 0..8 {
        if t.game.actions().len() <= 1 || t.pick().kind == "end-turn" {
            break;
        }
        t.act();
    }
    assert!(t.game.corp.deck.iter().any(|p| p.uid == agenda));
    assert!(
        !t.game
            .servers
            .iter()
            .any(|s| s.root.iter().any(|p| p.uid == jackson))
    );
}

#[test]
fn cyberdex_purges_clot_before_the_fast_score() {
    let mut t = Office::standard();
    let clot = t.rig("clot");
    t.put("cyberdex_virus_suite", "archives");
    t.add("biotic_labor");
    let doc = t.add("project_vitruvius");
    turn(&mut t, 3);
    assert!(t.game.runner.discard.iter().any(|p| p.uid == clot));
    assert!(t.scored(doc));
}

#[test]
fn mushin_sets_up_the_ambush_but_keeps_the_future_perfect_in_hq() {
    for bait in [true, false] {
        let mut t = Office::standard();
        let agenda = t.add("the_future_perfect");
        let mushin = t.add("mushin_no_shin");
        let trap = bait.then(|| t.add("project_junebug"));
        turn(&mut t, 2);
        assert!(t.in_hq(agenda));
        if let Some(trap) = trap {
            assert_eq!(t.piece(trap).advancement, 3);
        } else {
            assert!(t.in_hq(mushin));
        }
    }
}

#[test]
fn melange_stays_hidden_until_three_clicks_can_buy_the_payout() {
    let mut t = Office::standard();
    let mine = t.put("melange_mining_corp", "new");
    t.game.corp.credits = 2;
    turn(&mut t, 2);
    assert!(!t.piece(mine).rezzed);
    let bank = t.game.corp.credits;
    turn(&mut t, 3);
    assert!(t.piece(mine).rezzed);
    assert_eq!(t.game.corp.credits, bank + 6);
}

#[test]
fn reboot_astro_cannot_spend_its_counter_on_a_fresh_install() {
    let mut t = Office::standard();
    t.game.corp.credits = 14;
    t.add("reboot_biotic_labor");
    let astro = t.add("reboot_astroscript_pilot_program");
    turn(&mut t, 3);
    assert!(t.scored(astro));
    let next = t.add("project_beale");
    turn(&mut t, 3);
    assert!(!t.scored(next));
    assert_eq!(t.piece(astro).agenda, 1);
}

#[test]
fn tennin_advances_the_agenda_even_with_a_hidden_runner_target() {
    let mut t = Office::listed(&[("faust", 1)]);
    t.identity("tennin_institute_the_secrets_within");
    t.game.runner.identity.id = trace7_rules::id("apex_invasive_predator").unwrap();
    let hidden = t.rig("faust");
    t.game.piece_mut(hidden).unwrap().faceup = false;
    let agenda = t.put("nisei_mk_ii", "new");
    t.game.phase = Phase::Start;
    t.settle();
    assert_eq!(t.piece(agenda).advancement, 1);
    assert_eq!(t.piece(hidden).advancement, 0);
}

#[test]
fn hades_can_recover_and_stage_a_contested_score_after_a_prolonged_stalemate() {
    let mut t = Office::standard();
    t.game.turn = 31;
    t.game.corp.credits = 40;
    let mut p = t.copy("hades_fragment");
    p.faceup = true;
    t.game.corp.points += p.id.card().points.unwrap();
    t.game.corp.scored.push(p);
    discard(&mut t, "hedge_fund");
    let target = discard(&mut t, "mandatory_upgrades");
    t.game.phase = Phase::Start;
    t.settle();
    assert_eq!(t.game.corp.deck.last().unwrap().uid, target);
    let prize = t.game.corp.deck.pop().unwrap();
    t.game.corp.hand.push(prize);
    for _ in 0..3 {
        t.add("punitive_counterstrike");
    }
    turn(&mut t, 1);
    assert!(!t.site(target).is_empty());
    t.next_turn();
    turn(&mut t, 3);
    t.next_turn();
    turn(&mut t, 3);
    assert!(t.scored(target));
}
