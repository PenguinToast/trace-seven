//! tests/ai/passage.test.ts. Every hypothetical branch sees only the
//! pilot's own seat projection, public list and remembered disclosures.
use super::*;
mod replies;
mod strength;
use crate::tests::pilot::Pilot;
use serde_json::{Value, json};
use trace7_rules::{
    id,
    observation::{Run, RunCharge},
};

fn table(ice: Value, rig: Value, grip: &[&str]) -> Pilot {
    let mut p = Pilot::open(json!({
        "side":"runner","clicks":4,
        "corp":{"identity":"the_syndicate_profit_over_principle","credits":30,"deck":vec!["hedge_fund";8]},
        "runner":{"identity":"the_catalyst_convention_breaker","credits":30,"deck":vec!["sure_gamble";8],"hand":grip},
        "servers":[{"id":"hq","ice":ice}],
        "rig":rig
    }));
    p.until_action();
    p.game.goal = 6;
    p.opponent = List::from([(id("ice_wall").unwrap(), 2)]);
    p
}

fn host(p: &mut Pilot) {
    p.game.rig[0].host = Some(p.game.server("hq").unwrap().ice.last().unwrap().uid);
}

#[test]
fn projected_event_spends_only_the_needed_shared_credits_before_bypass() {
    let mut p = table(
        json!(["ice_wall"]),
        json!(["net_mercur", "public_terminal"]),
        &["inside_job"],
    );
    p.game.runner.credits = 0;
    p.game.rig[0].credits = 2;
    for (terminal, remaining) in [(0, 0), (1, 1)] {
        p.game.rig[1].credits = terminal;
        let v = p.observe();
        let seat = Seat::new(&v, &p.memory, p.context());
        let launch = attack(&seat, "inside_job");
        assert_eq!((launch.left.hand, launch.left.clicks), (0, 3));
        let arrival = launch.cross();
        assert_eq!((arrival.left.cash, arrival.left.temporary), (0, remaining));
    }
}

#[test]
fn a_sample_spends_expiring_money_first_and_the_used_holder_stays_spent() {
    let mut p = table(json!([]), json!(["cezve"]), &[]);
    p.game.rig[0].credits = 2;
    p.game.bad_pub = 1;
    let v = p.observe();
    let seat = Seat::new(&v, &p.memory, p.context());
    let route = attack(&seat, "");
    let (mut funds, clicks) = route.at_access();
    assert_eq!(funds.temporary, 3);
    for (price, next) in [(1, 3), (2, 2), (3, 1)] {
        funds.temporary = 3 - price;
        let retry = route.after_sample(funds, clicks).unwrap();
        assert_eq!(retry.left.temporary, next);
    }
}

#[test]
fn event_cost_does_not_move_a_central_credit_to_a_flexible_holder() {
    let p = table(
        json!([]),
        json!([{"id":"net_mercur","counters":{"credit":2}},{"id":"cezve","counters":{"credit":2}}]),
        &["inside_job"],
    );
    let v = p.observe();
    let seat = Seat::new(&v, &p.memory, p.context());
    let first = attack(&seat, "inside_job");
    assert_eq!(
        (first.left.cash, first.left.temporary),
        (v.runner.credits, 2)
    );
    let remote = Server {
        id: "remote1".into(),
        ..Default::default()
    };
    assert_eq!(first.follow_up(&remote).unwrap().left.temporary, 0);
    assert_eq!(first.retry().unwrap().left.temporary, 2);
}

#[test]
fn an_expiring_grant_cannot_replace_a_spent_stealth_credit() {
    let mut p = table(
        json!([{"id":"tollbooth","rezzed":true}]),
        json!(["refractor",{"id":"ghost_runner","counters":{"credit":1}}]),
        &[],
    );
    p.game.bad_pub = 6;
    let v = p.observe();
    let seat = Seat::new(&v, &p.memory, p.context());
    let first = attack(&seat, "").cross();
    assert!(!first.stopped);
    assert_eq!(
        (first.left.cash, first.left.temporary),
        (v.runner.credits, 2)
    );
    let second = first.retry().unwrap();
    assert_eq!(second.left.temporary, 6);
    assert!(second.cross().stopped);
    assert!(first.repeat_route(2).is_none());
}

fn attack<'a>(seat: &'a Seat<'a>, via: &str) -> Route<'a> {
    Route::launch(
        seat,
        seat.server("hq"),
        (!via.is_empty()).then(|| id(via).unwrap()),
    )
    .unwrap()
}

impl<'a> Route<'a> {
    fn cross(&self) -> Self {
        self.step(None).remove(0)
    }
    fn rezzed(&self, name: &str, fee: i64) -> Self {
        self.step(Some(responses::Rez {
            id: id(name).unwrap(),
            fee,
            keep: false,
        }))
        .remove(0)
    }
    fn account(&self, print: &str) -> &Account<'a> {
        self.tools
            .iter()
            .find(|a| a.face.id == id(print).ok())
            .unwrap()
    }
    fn resume(&self, v: &mut Observation) {
        v.phase = "movement";
        v.runner.passage.encounters = self.encounters;
        v.runner.passage.click_gains = self.gains;
        v.runner.credits = self.left.cash;
        v.runner.clicks = self.left.clicks;
        v.corp.credits = self.left.corp;
        v.run = Some(Run {
            server: self.site.id.clone(),
            source: self.via,
            source_handle: self.source.map(str::to_owned),
            phase: "movement",
            ice_ahead: self.ahead,
            credits: self.left.temporary,
            ..Default::default()
        });
    }
}

#[test]
fn a_low_bid_preserves_a_corp_rez_but_the_full_trace_exhausts_the_bank() {
    let mut p = table(json!(["reboot_draco"]), json!([]), &[]);
    p.game.runner.identity.id = id("noise_hacker_extraordinaire").unwrap();
    p.game.corp.credits = 3;
    p.game.runner.credits = 6;
    let mut v = p.observe();
    v.corp.bad_pub = 1;
    let seat = Seat::new(&v, &p.memory, p.context());
    let balances = attack(&seat, "")
        .step(None)
        .into_iter()
        .map(|r| (r.left.corp, r.left.cash, r.left.temporary))
        .collect::<Vec<_>>();
    assert_eq!(balances, [(3, 4, 0), (2, 3, 0), (1, 2, 0), (0, 1, 0)]);
}

#[test]
fn a_weakening_counter_spent_by_the_breaker_cannot_be_reused_on_a_retry() {
    let mut p = table(json!(["bastion"]), json!(["yusuf", "datasucker"]), &[]);
    p.game.runner.identity.id = id("kate_mac_mccaffrey_digital_tinker").unwrap();
    for n in [1, 2] {
        p.game.rig[1].virus = n;
        let v = p.observe();
        let seat = Seat::new(&v, &p.memory, p.context());
        let attempt = attack(&seat, "");
        let passed = attempt.cross();
        assert_eq!(passed.stopped, n == 1);
        if n == 2 {
            assert_eq!(passed.account("datasucker").virus, 0);
            assert_eq!(attempt.account("datasucker").virus, 2);
            assert!(passed.retry().unwrap().cross().stopped);
        }
    }
}

#[test]
fn a_retry_spends_a_retention_counter_or_loses_the_physical_breaker() {
    let mut p = table(
        json!(["ice_wall"]),
        json!(["crypsis", "gordian_blade"]),
        &[],
    );
    for stock in [0, 1] {
        p.game.rig[0].virus = stock;
        let v = p.observe();
        let seat = Seat::new(&v, &p.memory, p.context());
        assert_eq!(seat.can_repeat_layers(seat.server("hq"), 2), stock == 1);
        assert!(!seat.can_repeat_layers(seat.server("hq"), 3));
    }
}

#[test]
fn a_pass_pays_the_host_without_refreshing_charges_later_in_the_run_or_on_a_retry() {
    let mut p = table(
        json!(["ice_wall",{"id":"ice_wall","rezzed":false}]),
        json!(["kyuban",{"id":"cerberus_lady_h1","counters":{"power":1}}]),
        &[],
    );
    host(&mut p);
    let v = p.observe();
    let seat = Seat::new(&v, &p.memory, p.context());
    let r = attack(&seat, "");
    let dark = r.cross();
    assert_eq!(dark.left.cash, r.left.cash + 2);
    assert_eq!(dark.cross().ahead, 0);
    let paid = r.rezzed("ice_wall", 1);
    assert_eq!(paid.left.corp, r.left.corp - 1);
    assert_eq!(paid.account("cerberus_lady_h1").power, 0);
    assert_eq!(paid.left.cash, dark.left.cash);
    assert!(paid.cross().stopped);
    let second = paid.retry().unwrap().cross();
    assert!(second.stopped);
    assert_eq!(second.left.cash, paid.left.cash);
    assert_eq!(r.account("cerberus_lady_h1").power, 1);
}

fn anemone(agenda: bool) -> Pilot {
    let mut p = table(
        json!([{"id":"anemone","rezzed":false}]),
        json!([]),
        &["inside_job", "sure_gamble", "sure_gamble"],
    );
    p.game.corp.hand.push(p.game.corp.deck.pop().unwrap());
    if agenda {
        let mut card = p.game.corp.deck.pop().unwrap();
        card.id = id("project_atlas").unwrap();
        p.game.corp.hand.push(card);
        p.memory.knowledge.remember_public(&[], &["project_atlas"]);
        p.opponent = List::from([
            (id("anemone").unwrap(), 1),
            (id("project_atlas").unwrap(), 1),
            (id("hedge_fund").unwrap(), 9),
        ]);
    }
    p
}

#[test]
fn the_choice_to_rez_and_the_choice_to_pay_from_hq_both_precede_a_bypass() {
    let p = anemone(false);
    let v = p.observe();
    let seat = Seat::new(&v, &p.memory, p.context());
    let r = attack(&seat, "inside_job");
    let pool = List::from([(id("anemone").unwrap(), 1)]);
    let replies = r.replies(&pool).collect::<Vec<_>>();
    assert_eq!(replies.len(), 3);
    assert!(replies.contains(&responses::Reply::Decline));
    let hold = replies
        .iter()
        .copied()
        .filter_map(responses::Reply::payment)
        .find(|r| r.keep)
        .unwrap();
    let held = r.step(Some(hold)).remove(0);
    assert_eq!(held.left.corp, r.left.corp - hold.fee);
    assert_eq!((held.left.hq, held.left.hand), (1, 2));
    let fire = replies
        .into_iter()
        .filter_map(responses::Reply::payment)
        .find(|r| !r.keep)
        .unwrap();
    let hit = r.step(Some(fire)).remove(0);
    assert_eq!((hit.left.hand, hit.left.hq, hit.ahead), (0, 0, 0));
    assert_eq!((r.left.hand, r.left.hq), (2, 1));
}

#[test]
fn a_second_click_gain_returns_the_program_to_grip_and_a_third_run_spends_its_click() {
    let mut p = table(
        json!([{"id":"enigma","rezzed":false}]),
        json!(["pichacao"]),
        &[],
    );
    host(&mut p);
    let mut v = p.observe();
    let seat = Seat::new(&v, &p.memory, p.context());
    let first = attack(&seat, "").cross();
    let second = first.retry().unwrap().cross();
    let third = second.retry().unwrap().cross();
    assert_eq!(first.left.clicks, v.runner.clicks);
    assert_eq!(second.left.clicks, first.left.clicks);
    assert_eq!(second.left.hand, 1);
    let hosted = &first.site.ice[0].hosted[0];
    assert_eq!(hosted.id, id("pichacao").ok());
    assert_eq!(second.disappeared, [hosted.uid.as_str()]);
    assert_eq!(second.site.ice[0].hosted.len(), second.disappeared.len());
    assert_eq!(third.left.clicks, second.left.clicks - 1);
    v.runner.passage.click_gains = 1;
    let seat = Seat::new(&v, &p.memory, p.context());
    let replayed = attack(&seat, "").cross();
    assert_eq!(replayed.left.hand, 1);
    assert_eq!(
        replayed.disappeared,
        [replayed.site.ice[0].hosted[0].uid.as_str()]
    );
}

#[test]
fn a_retry_refreshes_the_first_break_and_accepts_counters_on_a_new_install() {
    let p = table(json!(["ice_wall", "rototurret"]), json!(["mongoose"]), &[]);
    let v = p.observe();
    let seat = Seat::new(&v, &p.memory, p.context());
    let dog = Seen {
        id: id("cerberus_lady_h1").ok(),
        uid: "install".into(),
        ..Default::default()
    };
    let mut first = attack(&seat, "").cross();
    assert!(first.cross().stopped);
    let power = effects(dog.id.unwrap(), Event::Installed)
        .find_map(|e| match e {
            Effect::Runner(RunnerEffect::Power(n)) => Some(i64::from(n)),
            _ => None,
        })
        .unwrap();
    first.tools.push(Account {
        face: &dog,
        power,
        virus: 0,
        prior: None,
        changed: false,
    });
    let second = first.retry().unwrap().cross();
    assert!(!second.stopped);
    let paid = second.cross();
    assert_eq!(paid.ahead, 0);
    assert_eq!(paid.account("cerberus_lady_h1").power, 3);
}

#[test]
fn an_outer_rez_can_remove_a_hosted_gain_or_lock_the_inner_click_break() {
    let mut p = table(
        json!(["eli_1_0",{"id":"bumi_1_0","rezzed":false}]),
        json!(["pichacao"]),
        &["inside_job"],
    );
    host(&mut p);
    let v = p.observe();
    let seat = Seat::new(&v, &p.memory, p.context());
    let r = attack(&seat, "inside_job");
    let trash = r.rezzed("bumi_1_0", 3);
    assert_eq!(trash.left.clicks, r.left.clicks);
    assert_eq!(trash.disappeared, [r.site.ice[1].hosted[0].uid.as_str()]);
    assert!(!trash.cross().stopped);
    let lock = r.rezzed("hakarl_1_0", 4);
    assert_eq!(lock.left.clicks, r.left.clicks + 1);
    assert!(lock.cross().stopped);
}

#[test]
fn a_paid_lock_blocks_clicks_on_a_later_run_but_not_a_funded_breaker() {
    // Orca can pump against this barrier, but only breaks sentries.
    // Corroder can buy both rows without using Hákarl's printed ability.
    for (tool, cash, locked, stopped) in [
        ("orca", 3, true, true),
        ("orca", 4, true, true),
        ("orca", 3, false, false),
        ("corroder", 4, true, false),
    ] {
        let mut p = table(json!(["hakarl_1_0"]), json!([tool]), &["sure_gamble"; 3]);
        p.game.runner.credits = cash;
        if locked {
            let source = trace7_rules::Source::from(&p.game.server("hq").unwrap().ice[0]);
            p.game.turn_effects.printed_ice_locks.push(source);
        }
        let v = p.observe();
        let seat = Seat::new(&v, &p.memory, p.context());
        assert_eq!(
            attack(&seat, "").cross().stopped,
            stopped,
            "{tool}, cash {cash}, locked {locked}"
        );
    }
}

#[test]
fn first_run_and_first_basic_run_taxes_expire_separately() {
    for credit in [true, false] {
        let p = table(json!([]), json!([]), &["dirty_laundry"]);
        let mut v = p.observe();
        v.runner.passage.charges = vec![RunCharge {
            server: "hq".into(),
            credits: 0,
            clicks: 0,
            first_run: i64::from(credit),
            first_basic: i64::from(!credit),
        }];
        let seat = Seat::new(&v, &p.memory, p.context());
        let event = attack(&seat, "dirty_laundry");
        let basic = event.retry().unwrap();
        let next = basic.retry().unwrap();
        assert_eq!(event.left.cash, v.runner.credits - 2 - i64::from(credit));
        assert_eq!(basic.left.cash, event.left.cash);
        assert_eq!(
            basic.left.clicks,
            event.left.clicks - 1 - i64::from(!credit)
        );
        assert_eq!(next.left.clicks, basic.left.clicks - 1);
    }
}

#[test]
fn a_resume_preserves_encounter_spending_and_a_retry_pays_the_launch_tax_again() {
    let mut p = table(
        json!(["ice_wall", "ice_wall"]),
        json!(["corroder",{"id":"mantle","counters":{"credit":1}}]),
        &[],
    );
    p.game.corp.identity.id = id("earth_station_sea_headquarters").unwrap();
    p.game.runner.credits = 3;
    let v = p.observe();
    let seat = Seat::new(&v, &p.memory, p.context());
    let first = attack(&seat, "").cross();
    assert_eq!((first.left.cash, first.left.temporary), (2, 0));
    let mut moved = p.observe();
    first.resume(&mut moved);
    moved
        .rig
        .iter_mut()
        .find(|f| f.id == id("mantle").ok())
        .unwrap()
        .counters
        .credit = 0;
    let second = Seat::new(&moved, &p.memory, p.context());
    let resumed = attack(&second, "");
    assert_eq!(resumed.ahead, 1);
    assert_eq!(resumed.left, first.left);
    let through = resumed.cross();
    assert_eq!(through.left.cash, 1);
    let again = through.retry().unwrap();
    assert_eq!(again.left.cash, 0);
    assert!(again.cross().stopped);
}

#[test]
fn a_break_lock_excludes_only_the_named_copy_until_the_next_run() {
    for spare in [false, true] {
        let rig = vec!["corroder"; 1 + usize::from(spare)];
        let p = table(json!(["ice_wall"]), json!(rig), &[]);
        let mut v = p.observe();
        v.phase = "movement";
        v.run = Some(Run {
            server: "hq".into(),
            phase: "movement",
            ice_ahead: 1,
            break_locks: vec![v.rig[0].uid.clone()],
            ..Default::default()
        });
        let seat = Seat::new(&v, &p.memory, p.context());
        let live = attack(&seat, "");
        let wall = &live.site.ice[0];
        assert_eq!(seat.breaker_price(&v.rig[0], wall), None);
        assert_eq!(seat.row_price(wall), spare.then_some(1));
        let first = live.cross();
        assert_eq!(first.stopped, !spare);
        let retry = first.retry().unwrap();
        let passed = retry.cross();
        assert!(!passed.stopped);
        assert_eq!(passed.left.cash, retry.left.cash - 1);
    }
}

#[test]
fn a_retry_refreshes_rows_and_run_boosts_but_keeps_the_turn_modifier() {
    let p = table(json!(["bumi_1_0"]), json!(["carmen"]), &[]);
    let mut v = p.observe();
    v.run = Some(Run {
        server: "hq".into(),
        phase: "movement",
        ..Default::default()
    });
    v.phase = "movement";
    let wall = &mut v.servers.iter_mut().find(|s| s.id == "hq").unwrap().ice[0];
    for row in &mut wall.subs {
        row.broken = true;
    }
    *wall.strength.as_mut().unwrap() += 1;
    let turn_strength = wall.strength.unwrap();
    let base = v.rig[0].strength.unwrap();
    v.rig[0].strength = Some(base + 2);
    v.rig[0].temporary_strength = 2;
    let seat = Seat::new(&v, &p.memory, p.context());
    let moved = attack(&seat, "");
    assert_eq!(moved.ahead, 0);
    assert!(moved.site.ice[0].subs.iter().all(|r| r.broken));
    let again = moved.retry().unwrap();
    assert_eq!(again.site.ice[0].strength, Some(turn_strength));
    let face = again.account("carmen").face;
    assert!(!again.transient);
    assert_eq!(face.strength.unwrap() - face.temporary_strength, base);
    assert_eq!(again.cross().left.cash, again.left.cash - 4);
}

#[test]
fn a_paid_event_uses_its_original_copy_instead_of_a_second_card_in_grip() {
    let p = table(json!([]), json!([]), &["inside_job"]);
    let mut v = p.observe();
    v.phase = "choice";
    v.focus = Some(Seen {
        uid: "paid".into(),
        id: id("inside_job").ok(),
        ..Default::default()
    });
    let seat = Seat::new(&v, &p.memory, p.context());
    let r = attack(&seat, "inside_job");
    assert_eq!(r.source, Some("paid"));
    assert_eq!(
        (r.left.cash, r.left.clicks),
        (v.runner.credits, v.runner.clicks)
    );
    assert_eq!(r.left.hand, v.hand.len() as i64);
    assert_eq!(r.actor.hand, v.hand);
}

#[test]
fn both_forecasts_charge_the_second_bypass_only_after_two_encounters() {
    for active in [true, false] {
        let mut p = table(
            json!(["ice_wall",{"id":"ice_wall","rezzed":active}]),
            json!([]),
            &["s_dobrado"],
        );
        p.game.corp.credits = 0;
        let mut v = p.observe();
        v.runner.points = 4;
        let seat = Seat::new(&v, &p.memory, p.context());
        let expected = 1 + i64::from(active);
        let forecast = seat
            .bypass_passage(seat.server("hq"), id("s_dobrado").unwrap())
            .unwrap();
        assert_eq!(v.runner.clicks - forecast.clicks, expected);
        let first = attack(&seat, "s_dobrado").cross();
        assert_eq!(first.left.clicks, v.runner.clicks - 1);
        let mut movement = p.observe();
        first.resume(&mut movement);
        movement.runner.points = 4;
        let after = Seat::new(&movement, &p.memory, p.context());
        let resumed = attack(&after, "");
        for run in [first, resumed] {
            let through = run.cross();
            assert_eq!(through.ahead, 0);
            assert_eq!(through.left.clicks, v.runner.clicks - expected);
        }
    }
}

#[test]
fn letting_the_corp_cycle_hq_preserves_the_route_but_changes_known_cards() {
    let mut p = table(json!(["miraju"]), json!([]), &["inside_job"]);
    p.memory
        .knowledge
        .remember_public(&["hedge_fund"], &["project_atlas"]);
    let mut v = p.observe();
    v.corp.hand_size = 1;
    let seat = Seat::new(&v, &p.memory, p.context());
    let before = attack(&seat, "");
    assert_eq!(before.single_access("hq"), id("project_atlas").ok());
    let through = before.cross();
    assert!(!through.stopped && through.unbroken);
    assert_eq!(through.ahead, 0);
    assert_eq!(through.left.cash, before.left.cash);
    assert_eq!(through.left.clicks, before.left.clicks);
    assert_eq!(through.single_access("hq"), None);
    assert_eq!(through.single_access("rd"), None);
    // A bypass also keeps the breach, without giving the Corp the cycle.
    let bypass = attack(&seat, "inside_job").cross();
    assert_eq!(bypass.single_access("hq"), id("project_atlas").ok());
    assert_eq!(bypass.single_access("rd"), id("hedge_fund").ok());

    // Replacement damage is a real threat even with the same trigger.
    let mut guard = seat.server("hq").ice[0].clone();
    guard.subs[0].effect.damage = Some(1);
    assert_eq!(seat.breaks_needed(&guard), 1);
    assert!(seat.ice_threat(&guard) > 0);
}

#[test]
fn hidden_payment_cannot_turn_a_remembered_agenda_into_a_guaranteed_steal() {
    let mut p = anemone(true);
    let mut v = p.observe();
    v.runner.points = v.runner.goal - 2;
    let seat = Seat::new(&v, &p.memory, p.context());
    let run = attack(&seat, "inside_job");
    let pool = List::from([(id("anemone").unwrap(), 1)]);
    let fire = run
        .replies(&pool)
        .filter_map(responses::Reply::payment)
        .find(|r| !r.keep)
        .unwrap();
    let hit = run.step(Some(fire)).remove(0);
    assert_eq!((hit.left.hq, hit.archive_size()), (1, 1));
    for central in ["hq", "archives", "rd"] {
        assert!(!hit.certain_finish(central));
        assert_eq!(hit.single_access(central), None);
    }
    assert!(seat.can_remove_prize(seat.server("hq"), run.via));
    assert_eq!(
        seat.memory.knowledge.known_hq().collect::<Vec<_>>(),
        [id("project_atlas").unwrap()]
    );
    p.memory
        .knowledge
        .remember_public(&["hedge_fund"], &["project_atlas"]);
    let seat = Seat::new(&v, &p.memory, p.context());
    let known = attack(&seat, "inside_job").step(Some(fire)).remove(0);
    assert_eq!(known.single_access("rd"), id("hedge_fund").ok());
}

#[test]
fn floating_damage_leaves_the_inner_break_funded_from_three_distinct_accounts() {
    let mut p = table(
        json!(["ice_wall", "wall_of_thorns"]),
        json!(["corroder", {"id":"mantle", "counters":{"credit":1}}]),
        &["sure_gamble"; 4],
    );
    p.game.runner.credits = 3;
    p.game.runner.points = p.game.goal - 2;
    p.opponent.insert(id("offworld_office").unwrap(), 2);
    let mut v = p.observe();
    v.corp.bad_pub = 1;
    let seat = Seat::new(&v, &p.memory, p.context());
    let outer = attack(&seat, "").cross();
    // Three boosts, one stop, then two net damage. The two
    // expiring credits were consumed and the inner fee is still due.
    assert_eq!(
        (
            outer.left.cash,
            outer.left.temporary,
            outer.carry.breaker_bank.total(),
            outer.left.hand
        ),
        (1, 0, 0, 2)
    );
    let inner = outer.cross();
    assert!(!inner.stopped);
    assert_eq!((inner.left.cash, inner.left.hand), (0, 2));
    assert!(inner.retry().unwrap().cross().stopped);
}

#[test]
fn draw_over_the_discard_limit_to_survive_an_unrevealed_rez_and_damage_row() {
    let mut p = anemone(true);
    p.game.runner.hand.pop();
    p.game.runner.core = 3;
    let v = p.observe();
    let s = Seat::new(&v, &p.memory, p.context());
    let run = v
        .offers
        .iter()
        .position(|o| o.kind == "run" && o.server.as_deref() == Some("hq"))
        .unwrap();
    assert_eq!(s.hand.len(), 2);
    assert_eq!(s.grip_after_draws(2, 1), 2);
    assert_eq!(
        s.draw_against_rez(run).map(|i| v.offers[i].kind.key()),
        Some("draw")
    );
}

#[test]
fn protect_a_basic_or_installed_central_run_from_a_lethal_paid_rez() {
    let mut p = table(
        json!([{"id":"anemone","rezzed":false}]),
        json!(["conduit"]),
        &["sure_gamble", "sure_gamble"],
    );
    let ice = p.game.server_mut("hq").unwrap().ice.pop().unwrap();
    p.game.server_mut("rd").unwrap().ice.push(ice);
    p.game.corp.hand.push(p.game.corp.deck.pop().unwrap());
    p.opponent = List::from([(id("anemone").unwrap(), 1), (id("hedge_fund").unwrap(), 8)]);
    for (clicks, cash, expected) in [(2, 30, true), (1, 30, true), (1, 0, false)] {
        p.game.runner.clicks = clicks;
        p.game.corp.credits = cash;
        let v = p.observe();
        let seat = Seat::new(&v, &p.memory, p.context());
        for kind in ["run", "ability"] {
            let run = v
                .offers
                .iter()
                .position(|a| {
                    a.kind == kind
                        && (a.server.as_deref() == Some("rd") || a.id == id("conduit").ok())
                })
                .unwrap();
            assert_eq!(
                seat.draw_against_rez(run).map(|i| v.offers[i].kind.key()),
                expected.then_some("draw")
            );
        }
    }
}

#[test]
fn draw_before_a_possible_lethal_trace_only_if_the_reply_is_funded() {
    let mut p = table(
        json!([{"id":"assassin","rezzed":false}]),
        json!([]),
        &["sure_gamble"; 2],
    );
    p.opponent = List::from([(id("assassin").unwrap(), 1)]);
    let prepare = |p: &Pilot| {
        let v = p.observe();
        let s = Seat::new(&v, &p.memory, p.context());
        let run = v
            .offers
            .iter()
            .position(|a| a.kind == "run" && a.server.as_deref() == Some("hq"))
            .unwrap();
        s.draw_against_rez(run).map(|i| v.offers[i].kind.key())
    };
    assert_eq!(prepare(&p), None);
    p.game.runner.credits = 5;
    assert_eq!(prepare(&p), Some("draw"));
    p.game.corp.credits = 0;
    assert_eq!(prepare(&p), None);
}

#[test]
fn drawing_for_survival_covers_the_hit_before_the_exit_on_an_outer_rez() {
    for size in [1, 3] {
        let mut p = table(
            json!([{"id":"karuna","rezzed":false}]),
            json!([]),
            &["sure_gamble"; 3][..size],
        );
        p.opponent = List::from([(id("karuna").unwrap(), 1)]);
        let v = p.observe();
        let seat = Seat::new(&v, &p.memory, p.context());
        let run = v
            .offers
            .iter()
            .position(|a| a.kind == "run" && a.server.as_deref() == Some("hq"))
            .unwrap();
        assert_eq!(seat.draw_against_rez(run).is_some(), size == 1);
    }
}
