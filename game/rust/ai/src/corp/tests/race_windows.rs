//! tests/ai/raceWindows.test.ts. These positions preserve the exact counts
//! the pilot receives; neither side receives the other seat's physical hand.
use super::office::{Office, pool};
use crate::{ARCHITECT, Memory, Seat};
use trace7_rules::{Action, Phase, Side::Runner, id};

const HQ: &str = "send_a_message";
const DAMAGE: &str = "end_of_the_line";
const OFFICE: &str = "offworld_office";

fn corp() -> Office {
    let mut t = Office::listed(&[("sure_gamble", 8)]);
    t.game.corp.credits = 14;
    t.game.runner.credits = 5;
    t
}

#[test]
fn installs_competing_for_an_empty_hq_leave_room_to_draw_first() {
    use crate::tests::pilot::registered;
    let mut table = Office::new();
    table.own = registered("boosted-corp");
    table.opponent = registered("boosted-runner");
    table.game.goal = 7;
    table.game.corp.clicks = 3;
    table.game.corp.credits = 5;
    table.game.runner.credits = 3;
    table.game.runner.points = 4;
    table.game.corp.points = 1;
    table.live("palisade", "rd");
    table.put("bran_1_0", "rd");
    let wall = table.live("palisade", "new");
    table.put("manegarm_skunkworks", &table.site(wall));
    table.rig("conduit");
    for id in ["diviner", "tithe", "bran_1_0", "seamless_launch"] {
        table.add(id);
    }
    assert_eq!(table.pick().kind, "draw");
}

#[test]
fn find_the_agenda_before_banking_two_credits_for_a_new_layer() {
    use crate::tests::pilot::registered;
    let mut table = Office::new();
    table.own = registered("boosted-corp");
    table.opponent = registered("boosted-runner");
    table.game.goal = 7;
    table.game.corp.clicks = 3;
    table.game.corp.credits = 4;
    table.game.runner.credits = 3;
    table.game.runner.points = 4;
    super::forfeit::scored(&mut table, "superconducting_hub");
    table.game.corp.points = 5;
    table.live("palisade", "rd");
    table.put("karuna", "rd");
    table.live("bran_1_0", "rd");
    table.put("bran_1_0", "hq");
    let wall = table.live("palisade", "new");
    table.put("manegarm_skunkworks", &table.site(wall));
    table.rig("conduit");
    for id in ["diviner", "tithe", "funhouse", "diviner", "tithe"] {
        table.add(id);
    }
    assert_eq!(table.pick().kind, "draw");
    table.game.corp.clicks = 1;
    assert_eq!(table.pick().kind, "credit");
}

fn act(t: &mut Office, clicks: u8) -> &'static str {
    t.game.corp.clicks = clicks;
    t.pick().kind.key()
}

#[test]
fn forecast_the_free_hq_slot_after_income_but_keep_cover_on_rd() {
    let mut t = Office::listed(&[("docklands_pass", 1)]);
    t.rig("docklands_pass");
    t.game.corp.clicks = 2;
    t.game.corp.credits = 5;
    t.game.runner.points = 4;
    t.add(OFFICE);
    let payout = t.add("hedge_fund");
    for _ in 0..3 {
        t.add("closed_accounts");
    }
    let orders_draw = |t: &Office| {
        let view = t.observe();
        let seat = Seat::new(&view, &t.memory, t.context());
        let plan = view
            .offers
            .iter()
            .position(|a| a.card == t.handle(payout))
            .unwrap();
        seat.draw_before_plan(plan, &seat.development_scores())
            .map(|i| view.offers[i].kind.key())
    };
    // Playing the transaction leaves one winning agenda in four cards
    // against two accesses. Its refill fits even if the draw comes first.
    t.memory.knowledge.remember_public(&["hedge_fund"], &[]);
    assert_eq!(orders_draw(&t), Some("draw"));
    t.memory
        .knowledge
        .remember_public(&["hedge_fund", OFFICE], &[]);
    assert_eq!(orders_draw(&t), None);
}

#[test]
fn a_multiaccess_threat_changes_whether_a_full_hand_digs_before_end_of_turn() {
    let mut t = corp();
    t.opponent.insert(id("conduit").unwrap(), 1);
    for _ in 0..3 {
        t.add(HQ);
    }
    t.add(DAMAGE);
    assert_eq!(act(&mut t, 1), "draw");
    t.add(DAMAGE);
    assert_eq!(act(&mut t, 3), "credit");
    t.rig("conduit");
    assert_eq!(act(&mut t, 3), "draw");
    assert_eq!(act(&mut t, 1), "credit");
    t.add(HQ);
    assert_eq!(act(&mut t, 3), "credit");
}

#[test]
fn a_spare_click_can_dig_for_the_last_live_defense_if_remaining_misses_can_be_discarded() {
    let mut t = corp();
    let asset = "fujii_asset_retrieval";
    t.own = pool(&[
        (HQ, 3),
        (asset, 1),
        (DAMAGE, 2),
        ("palisade", 1),
        ("hedge_fund", 8),
    ]);
    for _ in 0..3 {
        t.add(HQ);
    }
    t.add(asset);
    let spare = t.add(DAMAGE);
    let extra = t.top(DAMAGE);
    let defense = t.top("palisade");
    assert_eq!(act(&mut t, 2), "draw");
    assert_eq!(act(&mut t, 1), "credit");
    let p = t.game.corp.deck.remove(1);
    assert_eq!(p.uid, extra);
    t.game.corp.hand.push(p);
    assert_eq!(act(&mut t, 3), "draw");
    assert_eq!(act(&mut t, 2), "credit");
    let p = t.game.corp.hand.pop().unwrap();
    t.game.corp.deck.push(p);
    let p = t.game.corp.deck.remove(0);
    assert_eq!(p.uid, defense);
    t.game.corp.discard.push(p);
    assert_eq!(act(&mut t, 2), "credit");
    let p = t.game.corp.discard.pop().unwrap();
    t.game.corp.deck.push(p);
    let p = t.game.corp.hand.remove(0);
    assert_eq!(p.uid, spare);
    t.game.corp.discard.push(p);
    t.add(asset);
    t.own.insert(id(asset).unwrap(), 2);
    assert_eq!(act(&mut t, 2), "draw");
}

#[test]
fn a_draw_over_the_agenda_limit_needs_two_live_answers_and_no_immediate_pair_win() {
    let mut t = corp();
    let low = "project_ingatan";
    t.own = pool(&[
        (low, 3),
        (OFFICE, 3),
        ("palisade", 2),
        ("hedge_fund", 8),
        (DAMAGE, 1),
    ]);
    for _ in 0..3 {
        t.add(low);
    }
    for _ in 0..2 {
        t.add(OFFICE);
    }
    t.add(DAMAGE);
    t.top(OFFICE);
    t.top("palisade");
    t.top("palisade");
    assert_eq!(act(&mut t, 3), "draw");
    t.game.runner.points = 2;
    assert_eq!(act(&mut t, 3), "credit");
    t.game.runner.points = 0;
    let p = t.game.corp.deck.remove(0);
    t.game.corp.discard.push(p);
    assert_eq!(act(&mut t, 3), "credit");
}

#[test]
fn build_a_stronger_barrier_after_funding_the_other_central_and_the_score() {
    let mut t = corp();
    t.live("pharos", "hq");
    let uid = t.put("palisade", "rd");
    t.add(OFFICE);
    t.add(DAMAGE);
    t.add(DAMAGE);
    let rez = t.piece(uid).id.card().cost.unwrap();
    for level in [1, ARCHITECT] {
        t.level = level;
        for (bank, paid, expected) in [
            (7, false, "credit"),
            (5 + rez, false, "advance"),
            (7, true, "advance"),
        ] {
            t.game.corp.credits = bank;
            t.game.piece_mut(uid).unwrap().rezzed = paid;
            assert_eq!(act(&mut t, 1), expected, "{level} {bank} {paid}");
        }
    }
}

#[test]
fn a_virtual_advancement_finishes_the_strength_investment() {
    let mut t = corp();
    let uid = t.live("pharos", "hq");
    let grid = t.put("satellite_grid", "hq");
    t.game.piece_mut(uid).unwrap().advancement = 2;
    for active in [false, true] {
        t.game.piece_mut(grid).unwrap().rezzed = active;
        let view = t.observe();
        let seat = Seat::new(&view, &t.memory, t.context());
        let ice = &seat.server("hq").ice[0];
        let advance = view
            .offers
            .iter()
            .find(|a| a.kind == "advance" && a.card.as_ref() == Some(&ice.uid))
            .unwrap();
        assert_eq!(seat.invest_in_ice(advance).unwrap() > 0, !active);
        let print = id("pharos").unwrap();
        let expected = i64::from(print.card().strength.unwrap()) + if active { 5 } else { 0 };
        assert_eq!(ice.counters.advancement, 2);
        assert_eq!(ice.strength, Some(expected));
        assert_eq!(
            crate::runner::projected_strength(print, "hq", ice),
            Some(expected)
        );
    }
}

#[test]
fn commit_the_third_agenda_only_when_the_contest_cannot_win() {
    let mut t = corp();
    let ice = t.put("bran_1_0", "new");
    let remote = Some(t.site(ice));
    t.add(OFFICE);
    t.add(OFFICE);
    assert_ne!(t.pick().server, remote);
    t.add(OFFICE);
    assert_eq!(t.pick().server, remote);
    t.game.runner.points = 4;
    assert_ne!(t.pick().server, remote);
}

#[test]
fn reserve_a_scoring_room_after_the_last_advancement_payoff_unless_income_is_held() {
    let mut t = corp();
    t.top("flood_the_market");
    t.add(OFFICE);
    t.own = pool(&[
        ("flood_the_market", 1),
        ("fully_operational", 2),
        ("nico_campaign", 3),
        ("palisade", 3),
        ("bran_1_0", 3),
    ]);
    let expand = |t: &Office| {
        let v = t.observe();
        Seat::new(&v, &Memory::default(), t.context()).expand_remotes()
    };
    assert!(expand(&t));
    let p = t.game.corp.deck.remove(0);
    t.game.corp.discard.push(p);
    assert!(!expand(&t));
    t.add("fully_operational");
    assert!(expand(&t));
}

fn runner() -> Office {
    let mut t = Office::prepared(crate::tests::pilot::Pilot::rig(Runner));
    t.game.active = Runner;
    t.game.side = Runner;
    for _ in 0..3 {
        t.add("unity");
    }
    t
}

#[test]
fn price_every_immediate_steal_before_preferring_rd_over_drawing() {
    let attack = |target: &str, prepared: bool| {
        let mut t = runner();
        if prepared && target == "sds_drone_deployment" {
            t.rig("unity");
        }
        t.game.runner.credits = if prepared && target == "bellona" {
            5
        } else {
            4
        };
        t.game.runner.clicks = if prepared && target == "melies_city_luxury_line" {
            2
        } else {
            1
        };
        t.game.runner.points = 4;
        t.top(target);
        t.opponent = pool(&[(target, 1), ("hedge_fund", 8)]);
        let turn = t.game.turn;
        t.memory.runs.prior_success(turn);
        let a = t.pick();
        a.server.unwrap_or_else(|| a.kind.key().into())
    };
    for target in ["melies_city_luxury_line", "bellona", "sds_drone_deployment"] {
        assert_eq!(attack(target, false), "draw", "{target}");
        assert_eq!(attack(target, true), "rd", "{target}");
    }
    assert_eq!(attack("project_vacheron", true), "draw");
    assert_eq!(attack(OFFICE, false), "rd");
}

#[test]
fn attack_empty_hq_to_access_rd_tracking_the_run_and_the_breach_separately() {
    let mut t = runner();
    let resource = "beatriz_friere_gonzalez";
    t.rig(resource);
    t.live("palisade", "rd");
    t.game.runner.clicks = 2;
    t.opponent = pool(&[("hedge_fund", 8), ("palisade", 1)]);
    assert_eq!(t.step().id, id(resource).ok());
    for _ in 0..60 {
        if t.game.run.is_none() && matches!(t.game.phase, Phase::Action | Phase::Response) {
            break;
        }
        if t.game.side == Runner {
            t.step();
        } else {
            t.apply(Action::Continue);
        }
    }
    assert!(t.game.run.is_none());
    assert_eq!(t.game.runner.clicks, 0);
    let v = t.observe();
    t.memory.runs.observe(&v, ARCHITECT);
    assert!(t.memory.runs.reached_server("hq"));
    assert!(!t.memory.runs.reached_server("rd"));
    assert_eq!(t.memory.runs.fresh_rd(), Some(false));
}

#[test]
fn avoid_a_last_click_tag_if_the_list_has_tag_damage() {
    for damage in [false, true] {
        let mut t = runner();
        let resource = "eru_ayase_pessoa";
        t.rig(resource);
        t.live("palisade", "rd");
        t.game.runner.clicks = 1;
        t.game.runner.points = 4;
        t.opponent = pool(&[
            (OFFICE, 2),
            ("palisade", 1),
            (if damage { DAMAGE } else { "hedge_fund" }, 3),
        ]);
        assert_eq!(t.pick().id == id(resource).ok(), !damage)
    }
}

#[test]
fn use_the_scored_counter_to_seed_an_ice_or_complete_a_held_transfer() {
    for transfer in [false, true] {
        let mut t = Office::standard();
        let first = t.put("ice_wall", "hq");
        let second = t.put("ice_wall", "rd");
        t.game.piece_mut(second).unwrap().advancement = 1;
        let source = super::forfeit::scored(&mut t, "firmware_updates");
        t.game.piece_mut(source).unwrap().agenda = 3;
        if transfer {
            t.add("trick_of_light");
        }
        let before = (t.game.corp.clicks, t.game.corp.credits);
        let expected = t.handle(source);
        assert_eq!(t.step().card, expected);
        let expected = t.handle(if transfer { second } else { first });
        assert_eq!(t.step().card, expected);
        assert_eq!((t.game.corp.clicks, t.game.corp.credits), before);
        assert_eq!(t.game.piece(source).unwrap().agenda, 2);
    }
}
