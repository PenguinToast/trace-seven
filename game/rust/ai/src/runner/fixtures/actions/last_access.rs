//! The last action is priced at the breach, including the exact agenda
//! value on the Runner's side and the shared budget through access.
use super::*;
use crate::runner::{closing::Receipts, contest::Attack};

fn finish(p: &mut Pilot, expected: &str) {
    settle(p);
    assert_eq!(p.game.winner, Some(Runner));
    assert_eq!(p.game.runner.scored[0].id.name(), expected);
}

// closing:22
#[test]
fn a_dive_prefers_the_points_an_agenda_yields_when_stolen() {
    let mut p = access_position(
        json!({"clicks":1,"corp":{"deck":["let_them_dream","offworld_office"]},"runner":{"hand":["deep_dive"]}}),
    );
    p.game.runner.points = 4;
    p.game.this_turn.successful = ["rd", "hq", "archives"].map(String::from).into();
    assert_eq!(p.step().id, id("deep_dive").ok());
    finish(&mut p, "offworld_office");
}
// closing:34
#[test]
fn the_immediate_archives_win_takes_precedence_only_when_funded() {
    for (print, expected) in [("project_vacheron", "archives"), ("bellona", "remote1")] {
        let mut p = access_position(
            json!({"clicks":1,"corp":{"discard":[print]},"runner":{"credits":4},"servers":[{"id":"remote1","root":["offworld_office"]}]}),
        );
        p.game.runner.points = 3;
        p.game.corp.discard[0].faceup = true;
        p.game.server_mut("remote1").unwrap().root[0].faceup = true;
        assert_eq!(p.pick().server.as_deref(), Some(expected), "{print}");
    }
}

// closing:45
#[test]
fn reserve_the_single_tax_payment_for_the_winning_agenda_in_archives() {
    let mut p = access_position(
        json!({"clicks":1,"corp":{"discard":["project_vacheron","offworld_office"]},
        "runner":{"credits":3},"servers":[{"id":"remote1","root":[{"id":"magistrate_revontulet","rezzed":true}]}]}),
    );
    p.game.runner.points = 3;
    p.apply(Action::Run("archives".into()));
    finish(&mut p, "project_vacheron");
}

#[test]
fn only_immediate_winning_points_beat_lethal_retaliation() {
    use trace7_rules::Side::Corp;
    for (server, points, choice, winner) in [
        ("rd", 0, "leave", Corp),
        ("hq", 0, "leave", Corp),
        ("archives", 3, "steal", Runner),
    ] {
        let mut p = access_position(json!({
            "corp":{"identity":"jinteki_personal_evolution",
                "deck":["project_vacheron"],"hand":["project_vacheron"],"discard":["project_vacheron"]},
            "runner":{"credits":3},
            "servers":[{"id":"remote1","root":[{"id":"magistrate_revontulet","rezzed":true}]}]
        }));
        p.game.runner.points = 3;
        let v = p.observe();
        let s = Seat::new(&v, &p.memory, p.context());
        let (due, forecast) = s
            .steal_terms(s.server(server), id("project_vacheron").unwrap())
            .unwrap();
        assert_eq!((due.credits, forecast), (3, i64::from(points)), "{server}");

        p.apply(Action::Run(server.into()));
        for _ in 0..32 {
            if p.observe()
                .offers
                .iter()
                .any(|o| o.access == Some(AccessKind::Steal))
            {
                break;
            }
            p.pass();
        }
        let view = p.observe();
        let steal = view.offers.iter().find_map(|o| o.steal).unwrap();
        assert_eq!(steal.points, points, "{server}");
        assert_eq!(p.pick().access.map(|k| k.key()), Some(choice), "{server}");

        // Actually take both offers, including the one Hard would decline.
        p.choose(|o| o.access == Some(AccessKind::Steal));
        settle(&mut p);
        assert_eq!(p.game.runner.points, 3 + points);
        assert_eq!(p.game.winner, Some(winner), "{server}");
    }
}

// closing:55
#[test]
fn a_still_hidden_agenda_needs_the_public_steal_tax_after_the_upgrade() {
    for credits in [4, 5] {
        let mut p = access_position(json!({"clicks":1,"runner":{"credits":credits},
        "servers":[{"id":"remote1","root":[{"id":"magistrate_revontulet","rezzed":true}]},
          {"id":"remote2","root":["the_holo_man","kingmaking"]}]}));
        p.game.runner.points = 5;
        let uid = p.game.server("remote2").unwrap().root[0].uid;
        p.apply(Action::Run("remote2".into()));
        finish(&mut p, "kingmaking");
        assert_eq!(
            p.game.corp.discard.iter().any(|piece| piece.uid == uid),
            credits == 5
        );
    }
}

// closing:68
#[test]
fn bank_the_last_credit_before_the_high_density_hq_breach() {
    let mut p = access_position(
        json!({"clicks":2,"corp":{"hand":["bellona","bellona"]},"runner":{"credits":4}}),
    );
    p.game.corp.deck.truncate(1);
    p.game.runner.points = 3;
    p.opponent = serde_json::from_value(json!({"bellona":2,"hedge_fund":1})).unwrap();
    assert_eq!(p.step().kind, "credit");
    p.until_action();
    assert_eq!(p.step().server.as_deref(), Some("hq"));
    finish(&mut p, "bellona");
}

// closing:88
#[test]
fn hq_density_only_counts_eligible_copies_after_hidden_assignments() {
    let mut p = access_position(json!({"clicks":1,
        "corp":{"hand":["let_them_dream"],"deck":["offworld_office"],"discard":["offworld_office"]},
        "servers":[{"id":"hq","ice":[{"id":"palisade","rezzed":false}]}]}));
    p.game.corp.deck.truncate(1);
    p.game.runner.points = 4;
    p.game.corp.discard[0].faceup = false;
    p.opponent =
        serde_json::from_value(json!({"palisade":1,"offworld_office":2,"let_them_dream":1}))
            .unwrap();
    let density = |p: &Pilot, top: &[&str]| {
        let v = p.observe();
        let mut m = p.memory.observed(&v);
        m.knowledge.remember_public(top, &[]);
        let s = Seat::new(&v, &m, p.context());
        s.hq_win_density(s.server("hq"))
    };
    assert!((density(&p, &[]) - 2. / 3.).abs() < 1e-12);
    assert_eq!(density(&p, &["offworld_office"]), 0.5);
    p.game.corp.discard[0].faceup = true;
    assert_eq!(density(&p, &["offworld_office"]), 0.);
}

fn value(
    p: &Pilot,
    server: &str,
    held: &[&str],
    top: &[&str],
    via: Option<PrintId>,
    fee: f64,
) -> f64 {
    let v = p.observe();
    let mut m = p.memory.observed(&v);
    m.knowledge.remember_public(top, held);
    let s = Seat::new(&v, &m, p.context());
    let site = s.server(server);
    let access = via
        .and_then(routes::source_run)
        .map_or(Access::None, |r| r.extra_access);
    let cash = s.credits;
    let income = Receipts {
        bank: cash,
        tax: fee,
        ..Default::default()
    };
    let score = |path: &Approach| s.closing_pressure(site, access, via, path, income);
    if site.ice.is_empty() {
        score(&Approach {
            unbroken: false,
            risk: 0,
            anonymous: 0,
            discard_stop: 0.,
            corp_credits: v.corp.credits,
            clicks: 0,
            credits: cash,
            program_spent: 0,
            run_stealth: 0,
            drained: 0,
            grip: 3,
            pending_install: false,
        })
    } else {
        s.breach_forecast(
            site,
            Attack {
                budget: cash,
                value: 0,
                grip: 0,
                tax: 0,
                entry: routes::Entry {
                    event: None,
                    cash,
                    clicks: 0,
                    setup: Default::default(),
                    pending_install: false,
                },
            },
            8,
            score,
        )
        .unwrap()
        .1
    }
}

// closing:158
#[test]
fn an_ice_assignment_must_leave_enough_money_for_the_winning_steal() {
    let mut p = access_position(
        json!({"clicks":1,"corp":{"hand":["enigma"],"deck":["bellona"]},
        "rig":["corroder"],"servers":[{"id":"rd","ice":[{"id":"ice_wall","rezzed":false}]}]}),
    );
    p.game.runner.points = 5;
    p.opponent =
        serde_json::from_value(json!({"hedge_fund":8,"bellona":1,"enigma":1,"ice_wall":1}))
            .unwrap();
    let mut quote = |corp, runner| {
        p.game.corp.credits = corp;
        p.game.runner.credits = runner;
        value(&p, "rd", &[], &[], None, 0.)
    };
    let open = quote(0, 5);
    assert!(open > 0.);
    assert!((quote(3, 6) / open - 0.5).abs() < 1e-9);
    assert_eq!(quote(3, 5), 0.);
}

// closing:132
#[test]
fn declining_density_after_two_known_hq_misses_is_priced_in_the_live_menu() {
    let mut p = access_position(
        json!({"clicks":1,"corp":{"hand":["hedge_fund","hedge_fund","bellona"]},
      "runner":{"credits":5},"rig":["hq_interface"]}),
    );
    p.game.corp.deck.truncate(3);
    p.game.runner.points = 5;
    p.opponent = serde_json::from_value(json!({"hedge_fund":5,"bellona":1})).unwrap();
    let blind = value(&p, "hq", &["hedge_fund"; 2], &[], None, 0.);
    let corp = &mut p.game.corp;
    corp.discard.append(&mut corp.deck);
    for piece in std::mem::take(&mut corp.hand) {
        if piece.id.name() == "hedge_fund" {
            corp.discard.push(piece);
        } else {
            corp.hand.push(piece);
        }
    }
    for p in &mut corp.discard {
        p.faceup = true;
    }
    let certain = value(&p, "hq", &[], &[], None, 0.);
    assert!(
        (blind / certain - 1. / 6.).abs() < 1e-9,
        "{blind} / {certain}"
    );
}

// closing:104
#[test]
fn a_known_miss_but_not_a_hidden_reversal_changes_the_winning_estimate() {
    let mut p = access_position(json!({"clicks":1,"corp":{"deck":vec!["hedge_fund";32]},
        "runner":{"credits":5},"rig":[{"id":"conduit","counters":{"virus":2}}]}));
    p.game.corp.deck[0].id = id("bellona").unwrap();
    p.game.runner.points = 5;
    p.game.corp.points = 5;
    p.opponent = serde_json::from_value(json!({"hedge_fund":39,"bellona":1})).unwrap();
    let quote = |p: &Pilot, via, top: &[&str]| value(p, "rd", &[], top, via, 5.);
    let single = quote(&p, None, &[]);
    let triple = quote(&p, id("conduit").ok(), &[]);
    p.game.runner.credits = 4;
    assert_eq!(quote(&p, None, &[]), 0.);
    p.game.runner.credits = 5;
    p.game.corp.deck.reverse();
    assert_eq!(quote(&p, None, &[]), single);
    assert_eq!(quote(&p, None, &["hedge_fund"]), 0.);
    let corp = &mut p.game.corp;
    for mut card in std::mem::take(&mut corp.deck) {
        if card.id.name() == "hedge_fund" {
            card.faceup = true;
            corp.discard.push(card);
        } else {
            corp.deck.push(card);
        }
    }
    let certain = quote(&p, None, &[]);
    assert!(certain > 0.);
    assert!((single / certain - 1. / 40.).abs() < 1e-9);
    assert!((triple / certain - 3. / 40.).abs() < 1e-9);
}

#[test]
fn evidence_of_a_protected_hand_does_not_turn_known_misses_into_prizes() {
    let mut p = access_position(json!({
        "corp":{"hand":["offworld_office","hedge_fund"], "deck":["hedge_fund","hedge_fund","offworld_office"]},
        "servers":[{"id":"hq","ice":[{"id":"ice_wall","rezzed":true}]}]
    }));
    p.game.corp.deck.truncate(3);
    p.game.runner.points = p.game.goal - 2;
    p.opponent =
        serde_json::from_value(json!({"offworld_office":2,"hedge_fund":3,"ice_wall":1})).unwrap();
    let mut v = p.observe();
    let read = |v: &Observation, held: &[&str]| {
        let mut m = p.memory.observed(v);
        m.knowledge.remember_public(&[], held);
        let s = Seat::new(v, &m, p.context());
        s.hq_win_density(s.server("hq"))
    };
    let neutral = read(&v, &[]);
    v.hq_changes
        .recent
        .push((v.corp_draws, trace7_rules::observation::HqChange::HiddenIce));
    v.hq_changes.count += 1;
    let blind = read(&v, &[]);
    assert!(blind > 2. / 5.);
    assert!(read(&v, &["hedge_fund"]) < 0.5);
    assert_eq!(read(&v, &["hedge_fund", "hedge_fund"]), 0.);
    v.hq_changes.recent.push((
        v.corp_draws,
        trace7_rules::observation::HqChange::Seen(id("hedge_fund").unwrap()),
    ));
    v.hq_changes.count += 1;
    assert!(read(&v, &[]) < blind);
    v.corp_draws += 8;
    assert_eq!(read(&v, &[]), neutral);
}
