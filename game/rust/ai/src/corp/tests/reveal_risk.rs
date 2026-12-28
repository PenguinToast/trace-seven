//! Runner replies to a publicly revealed agenda. The Corp knows the
//! Runner's list and the cards already seen, never the live grip order.
use super::{Seat, defense::Layer, office::Office};
use trace7_rules::{Uid, id};

struct Contest {
    table: Office,
    room: String,
    target: Uid,
}
impl std::ops::Deref for Contest {
    type Target = Office;
    fn deref(&self) -> &Office {
        &self.table
    }
}
impl std::ops::DerefMut for Contest {
    fn deref_mut(&mut self) -> &mut Office {
        &mut self.table
    }
}
impl Contest {
    fn new(ice: &str, list: &[(&str, u16)]) -> Self {
        let mut table = Office::listed(list);
        table.game.runner.points = table.game.goal - 2;
        let uid = table.live(ice, "new");
        let room = table.site(uid);
        assert!(table.piece(uid).rezzed);
        let target = table.add("project_ingatan");
        Self {
            table,
            room,
            target,
        }
    }
    fn rez(&mut self, id: &str) {
        let uid = self.table.live(id, &self.room);
        assert!(self.table.piece(uid).rezzed);
        assert_eq!(self.table.site(uid), self.room);
    }
    fn install(&mut self, name: &str) -> Uid {
        let uid = self.rig(name);
        assert!(self.game.rig.iter().any(|p| p.uid == uid));
        if super::defense::marked_break(id(name).unwrap()).is_some() {
            let target = self.game.server(&self.room).unwrap().ice[0].uid;
            self.game.runner_state.marked_ice.push((uid, Some(target)));
        }
        uid
    }
    fn discard(&mut self, id: &str) {
        let mut p = self.copy(id);
        p.faceup = true;
        self.game.runner.discard.push(p);
    }
    fn risk(&self, held: &[&str], expected: f64) {
        let mut v = self.observe();
        let mut memory = self.memory.observed(&v);
        memory.knowledge.remember_public(&[], held);
        v.runner.visible_hand = held
            .iter()
            .enumerate()
            .map(|(i, id)| super::card(id, &format!("known-{i}")))
            .collect();
        let seat = Seat::new(&v, &memory, self.context());
        let target = self.handle(self.target).unwrap();
        let agenda = v.hand.iter().find(|p| p.uid == target).unwrap();
        let chance = seat.reveal_risk(seat.server(&self.room), Layer::Current, 12, 0, agenda);
        assert!(
            (chance - expected).abs() < 1e-10,
            "expected {expected}, got {chance}, held {held:?}, grip {}, credits {}",
            v.runner.hand_size,
            v.runner.credits
        );
    }
}

#[test]
fn projected_event_can_be_drawn_but_cannot_be_played_before_the_draw() {
    let mut t = Contest::new("ice_wall", &[("inside_job", 1), ("sure_gamble", 7)]);
    t.game.runner.credits = 2;
    t.game.runner.deck[0].id = id("inside_job").unwrap();
    let v = t.observe();
    assert_eq!((v.runner.hand_size, v.runner.deck), (0, 8));
    assert!(v.opening_event(id("inside_job").unwrap(), None).is_none());
    let seat = Seat::new(&v, &t.memory, t.context());
    let target = t.handle(t.target).unwrap();
    let agenda = v.hand.iter().find(|p| p.uid == target).unwrap();
    assert_eq!(
        seat.contest_risk(seat.server(&t.room), Layer::Current, 12, agenda),
        0.
    );
    t.risk(&[], 3. / 8.);
    t.game.runner.deck.reverse();
    t.risk(&[], 3. / 8.);
    t.game.runner.credits = 0;
    t.risk(&[], 1. / 8.);
}

#[test]
fn projected_event_and_theft_spend_each_hosted_credit_once() {
    for source in ["net_mercur", "public_terminal"] {
        let mut t = Contest::new("ice_wall", &[("inside_job", 1), (source, 1)]);
        t.target = t.add("napd_contract");
        t.add("inside_job");
        let uid = t.install(source);
        t.game.piece_mut(uid).unwrap().credits = 1;
        // Three credit actions, a two-credit bypass and a four-credit theft.
        t.game.runner.credits = 1;
        t.risk(&["inside_job"], 0.);
        t.game.runner.credits = 2;
        t.risk(&["inside_job"], 1.);
    }
}

// revealRisk:25
#[test]
fn discounted_breaker_and_run_event_share_one_unknown_grip() {
    let mut t = Contest::new(
        "n_pot",
        &[
            ("sang_kancil", 2),
            ("overclock", 2),
            ("dzmz_optimizer", 1),
            ("sure_gamble", 6),
        ],
    );
    t.rez("manegarm_skunkworks");
    t.install("dzmz_optimizer");
    t.add("overclock");
    t.add("sang_kancil");
    t.game.runner.credits = 3;
    t.risk(&[], 4. / 45.);
    t.risk(&["sang_kancil"], 2. / 9.);
    let both = ["sang_kancil", "overclock"];
    t.risk(&both, 1.);
    let payment = t.target;
    t.target = t.add("melies_city_luxury_line");
    t.risk(&both, 0.);
    t.target = payment;
    t.game.runner.credits = 2;
    t.risk(&both, 0.);
    t.game.runner.credits = 4;
    t.risk(&[], 17. / 45.);
}

// revealRisk:47
#[test]
fn a_marked_break_costs_a_draw_and_cannot_answer_both_layers() {
    let mut t = Contest::new("palisade", &[("boomerang", 1), ("sure_gamble", 7)]);
    t.risk(&[], 2. / 8.);
    let first = t.target;
    t.target = t.add("melies_city_luxury_line");
    t.risk(&[], 1. / 8.);
    t.target = first;
    t.rez("palisade");
    t.risk(&[], 0.);
}

// revealRisk:57
#[test]
fn a_newly_hosted_program_has_one_counter_and_cannot_come_from_the_heap() {
    let list = [("botulus", 1), ("sure_gamble", 7)];
    let mut t = Contest::new("palisade", &list);
    t.risk(&[], 2. / 8.);
    t.discard("botulus");
    t.risk(&[], 0.);
    Contest::new("kessleroid", &list).risk(&[], 0.);
}

// revealRisk:66
#[test]
fn breaking_with_clicks_leaves_only_the_cash_route_through_the_gate() {
    let mut t = Contest::new("bran_1_0", &[("sure_gamble", 8)]);
    t.rez("manegarm_skunkworks");
    t.game.runner.credits = 3;
    t.risk(&[], 0.);
    t.game.runner.credits = 4;
    t.risk(&[], 1.);
    t.target = t.add("melies_city_luxury_line");
    t.risk(&[], 0.);
}

// revealRisk:76
#[test]
fn marked_break_reserves_the_outer_break_and_the_steal_click() {
    let mut t = Contest::new(
        "sleipnir",
        &[("boomerang", 1), ("propeller", 1), ("sure_gamble", 8)],
    );
    t.install("boomerang");
    t.rez("tatu_bola");
    t.rez("manegarm_skunkworks");
    let propeller = t.install("propeller");
    t.game.piece_mut(propeller).unwrap().power = 4;
    t.target = t.add("melies_city_luxury_line");
    t.game.runner.credits = 0;
    t.risk(&[], 0.);
    t.game.runner.credits = 1;
    t.risk(&[], 1.);
}

// revealRisk:91
#[test]
fn a_two_row_tool_leaves_the_unbroken_damage_in_the_price() {
    let mut t = Contest::new("boto", &[("boomerang", 1), ("sure_gamble", 8)]);
    t.install("boomerang");
    let stack = std::mem::take(&mut t.game.runner.deck);
    t.game.runner.discard.extend(stack);
    t.add("sure_gamble");
    // Installing the only HQ card leaves neither discard-to-stop row
    // payable. With a spare card, both rows must be broken instead.
    t.risk(&[], 1.);
    t.add("hedge_fund");
    t.risk(&[], 0.);
    t.add("sure_gamble");
    t.risk(&[], 1.);
}

// revealRisk:101
#[test]
fn runner_draw_and_economy_clicks_compete_before_installing_at_match_point() {
    let mut t = Contest::new("ping", &[("rising_tide", 1), ("sure_gamble", 8)]);
    let room = t.room.clone();
    t.put("doomscroll", &room);
    t.install("rising_tide");
    t.game.runner.credits = 0;
    t.game.corp.clicks = 2;
    t.game.runner.points = t.game.goal - 1;
    t.game.runner.tags = 1;
    t.risk(&[], 0.);
    assert_eq!(t.pick().server.as_ref(), Some(&room));
    t.game.runner.tags = 0;
    t.risk(&[], 1.);
    assert_ne!(t.pick().server.as_ref(), Some(&room));
}

// revealRisk:125
#[test]
fn only_a_nonwinning_steal_needs_to_survive_retaliation() {
    let mut t = Contest::new("ping", &[("rising_tide", 1), ("sure_gamble", 8)]);
    t.rez("bathynomus");
    t.install("rising_tide");
    t.target = t.add("fujii_asset_retrieval");
    t.add("sure_gamble");
    t.game.runner.credits = 0;
    t.risk(&[], 1.);
    t.game.runner.points = 0;
    t.risk(&[], 0.);
}

// revealRisk:138
#[test]
fn grip_already_lost_to_damage_cannot_boost_an_inner_breaker() {
    let mut t = Contest::new("palisade", &[("audrey_v2", 1), ("sure_gamble", 8)]);
    t.rez("doomscroll");
    let uid = t.install("audrey_v2");
    t.game.piece_mut(uid).unwrap().virus = 1;
    t.game.runner.credits = 0;
    t.game.runner.tags = 1;
    t.add("sure_gamble");
    t.risk(&[], 0.);
    t.add("sure_gamble");
    t.risk(&[], 1.);
}

// revealRisk:152
#[test]
fn an_in_run_tutor_keeps_one_click_for_the_gate_and_needs_a_live_target() {
    let mut t = Contest::new("palisade", &[("self_modifying_code", 3), ("gauss", 1)]);
    t.rez("manegarm_skunkworks");
    t.add("self_modifying_code");
    t.game.runner.credits = 4;
    let known = ["self_modifying_code"];
    t.risk(&known, 0.);
    t.game.runner.identity.id = id("arissana_rocha_nahu_street_artist").unwrap();
    t.risk(&known, 1.);
    t.discard("gauss");
    t.risk(&known, 0.);
}

#[test]
fn removing_the_outer_wall_can_enable_a_second_run_for_access() {
    let mut t = Contest::new("wall_of_static", &[("eater", 2), ("knifed", 1)]);
    t.install("eater");
    t.add("knifed");
    t.game.runner.credits = 4;
    t.risk(&["knifed"], 1.);
    t.rez("wall_of_static");
    t.risk(&["knifed"], 0.);
}

#[test]
fn projected_event_funding_expires_after_the_opening_run_spends_it() {
    let mut t = Contest::new(
        "wall_of_static",
        &[
            ("eater", 1),
            ("knifed", 1),
            ("overclock", 1),
            ("public_terminal", 1),
        ],
    );
    t.target = t.add("napd_contract");
    t.install("eater");
    t.install("public_terminal");
    t.add("knifed");
    t.add("overclock");
    let held = ["knifed", "overclock"];
    // Terminal covers Knifed. Two wages cover the break. Overclock's
    // one-credit play cost must be paid before the five-credit grant.
    t.game.runner.credits = 0;
    t.risk(&held, 0.);
    t.game.runner.credits = 1;
    t.risk(&held, 1.);
}

#[test]
fn access_damage_precedes_even_a_winning_steal_and_can_protect_an_open_room() {
    let mut table = Office::standard();
    table.identity("jinteki_personal_evolution");
    table.game.runner.points = table.game.goal - 2;
    let target = table.add("fetal_ai");
    let mut t = Contest {
        table,
        room: "new".into(),
        target,
    };
    t.game.runner.deck.clear();
    t.game.runner.credits = 10;
    t.game.corp.credits = 10;
    t.add("sure_gamble");
    // The second card pays for access. The hit after a nonwinning
    // theft would require a third, but the point victory comes first.
    t.risk(&[], 0.);
    assert_eq!(t.pick().server.as_deref(), Some("new"));
    t.add("sure_gamble");
    t.risk(&[], 1.);
    assert_ne!(t.pick().server.as_deref(), Some("new"));
    t.game.runner.hand.pop();
    t.turn(3);
    assert_eq!(t.piece(target).advancement, 2);
    t.next_turn();
    t.turn(3);
    assert!(t.scored(target));
}
