//! Compare the same public routes, commits and projected risks as the
//! historical split-run scenarios. The pilot sees a list, never deck order.
use super::office::*;
use crate::{List, Seat};
use trace7_rules::Side::Runner;

fn board(need: i16) -> Office {
    let mut t = Office::standard();
    t.game.corp.deck.clear();
    t.game.runner.points = t.game.goal_for(Runner) - need;
    for print in ["offworld_office", "hedge_fund", "hedge_fund", "hedge_fund"] {
        t.add(print);
        t.top(print);
    }
    t
}
fn inventory(t: &Office) -> List {
    let g = &t.game;
    let mut own = List::new();
    for p in g
        .corp
        .hand
        .iter()
        .chain(&g.corp.deck)
        .chain(&g.corp.discard)
        .chain(&g.corp.scored)
        .chain(&g.runner.scored)
        .chain(g.servers.iter().flat_map(|s| s.root.iter().chain(&s.ice)))
    {
        *own.entry(p.id).or_default() += 1;
    }
    own
}
fn inspect<T>(t: &Office, f: impl FnOnce(Seat<'_>) -> T) -> T {
    let own = inventory(t);
    let v = t.observe();
    let mut ctx = t.context();
    ctx.own = Some(&own);
    f(Seat::new(&v, &t.memory, ctx))
}
fn danger(t: &Office) -> f64 {
    inspect(t, |x| x.split_danger())
}
fn risk(t: &Office) -> f64 {
    inspect(t, |x| x.central_exposure_risk())
}
fn profiles(t: &Office) -> Vec<(usize, f64)> {
    inspect(t, |x| x.split_access(x.hand.len(), None))
}
fn hit(t: &Office, s: &str) -> f64 {
    inspect(t, |x| x.central_exposure(s).0)
}
fn blocked() -> Office {
    let mut t = board(4);
    t.live("maskirovka", "rd");
    t.live("maskirovka", "hq");
    t.rig("baker");
    t
}
fn hidden(need: i16) -> Office {
    let mut t = board(need);
    t.put("maskirovka", "rd");
    t.put("maskirovka", "hq");
    t.rig("curupira");
    t.game.runner.credits = 2;
    t.game.corp.credits = 4;
    t
}

// splitRuns:29
#[test]
fn repeated_hq_visits_and_one_rd_sample_can_win_in_combination() {
    let mut t = board(4);
    inspect(&t, |x| {
        assert_eq!(x.central_exposure("hq").1, 0.);
        assert_eq!(x.central_exposure("rd").1, 0.);
    });
    let prior = risk(&t);
    assert_eq!(prior, (1. - 0.75f64.powi(3)) * 0.25);
    t.game.corp.deck.reverse();
    assert_eq!(risk(&t), prior);
    t.memory.knowledge.remember_public(&["hedge_fund"], &[]);
    assert_eq!(risk(&t), 0.);
    assert_eq!(danger(&board(2)), 1. - 0.75f64.powi(4));
}

// splitRuns:42
#[test]
fn moving_the_prize_to_a_new_remote_still_leaves_three_hq_attempts() {
    let mut t = board(4);
    let slot = t
        .game
        .corp
        .deck
        .iter()
        .position(|p| p.id.name() == "offworld_office")
        .unwrap();
    t.game.corp.deck.remove(slot);
    t.put("offworld_office", "new");
    assert_eq!(risk(&t), 1. - 0.75f64.powi(3));
}

// splitRuns:50
#[test]
fn shared_power_splits_across_two_breaches_once() {
    let mut t = board(4);
    let uid = t.rig("the_twinning");
    t.game.piece_mut(uid).unwrap().power = 2;
    assert_eq!(danger(&t), (1. - 0.75f64.powi(3)) * 0.75);
    t.game.piece_mut(uid).unwrap().power = 4;
    assert_eq!(danger(&t), (1. - 0.25 * 0.75f64.powi(2)) * 0.75);
}

// splitRuns:60
#[test]
fn pay_two_steal_fees_with_a_single_refreshed_restricted_account() {
    let mut t = board(4);
    t.live("magistrate_revontulet", "new");
    t.rig("cezve");
    t.game.runner.credits = 1;
    assert_eq!(danger(&t), 0.);
    t.game.runner.credits = 2;
    assert_eq!(danger(&t), 0.25 * 0.25);
}

// splitRuns:70
#[test]
fn rez_the_guard_once_and_break_it_each_visit() {
    let mut t = hidden(4);
    assert_eq!(danger(&t), 0.25 * 0.25);
    t.game.corp.credits = 8;
    assert_eq!(danger(&t), 0.);
}

// splitRuns:82
#[test]
fn one_stealth_redirect_can_open_either_central_but_never_both() {
    let mut t = blocked();
    assert_eq!(hit(&t, "hq"), 0.);
    let decoder_only = t.rig("lockpick");
    t.game.piece_mut(decoder_only).unwrap().credits = 1;
    assert_eq!(hit(&t, "hq"), 0.);
    let uid = t.rig("mantle");
    t.game.piece_mut(uid).unwrap().credits = 0;
    t.rig("the_twinning");
    for s in ["hq", "rd"] {
        assert_eq!(hit(&t, s), 0.5);
    }
    assert_eq!(risk(&t), 0.);
    let ice = t.add("maskirovka");
    inspect(&t, |x| {
        let price = |name: &str| {
            let a = x
                .view
                .offers
                .iter()
                .find(|a| a.card == t.handle(ice) && a.server.as_deref() == Some(name))
                .unwrap();
            x.ice_install(a, a.id.unwrap().card(), x.server(name))
        };
        assert!(price("archives") > price("hq"));
        assert!(price("archives") > price("rd"));
    });
    t.live("maskirovka", "archives");
    for s in ["hq", "rd"] {
        assert_eq!(hit(&t, s), 0.);
    }
}

#[test]
fn a_redirect_pays_for_archives_only_and_never_borrows_bad_publicity() {
    let mut t = blocked();
    let tool = t.rig("mantle");
    t.game.piece_mut(tool).unwrap().credits = 0;
    t.rig("the_twinning");
    t.game.runner.credits = 0;
    t.game.bad_pub = 8;
    let tax = t.live("cold_site_server", "hq");
    t.game.piece_mut(tax).unwrap().power = 3;
    assert_eq!(hit(&t, "hq"), 0.5);
    let origin = t.put("cold_site_server", "archives");
    t.game.piece_mut(origin).unwrap().power = 2;
    assert_eq!(hit(&t, "hq"), 0.5);
    let root = t.game.piece_mut(origin).unwrap();
    root.rezzed = true;
    root.faceup = true;
    assert_eq!(hit(&t, "hq"), 0.);
    t.game.runner.credits = 1;
    assert_eq!(hit(&t, "hq"), 0.5);
}

// splitRuns:108
#[test]
fn redirected_breach_cannot_reuse_the_other_run_initiator() {
    for guarded in ["hq", "rd"] {
        let mut t = board(4);
        t.live("maskirovka", guarded);
        t.rig("baker");
        t.rig("the_twinning");
        if guarded == "rd" {
            let uid = t.rig("conduit");
            t.game.piece_mut(uid).unwrap().virus = 3;
        }
        assert_eq!(danger(&t), 0.);
        let uid = t.rig("mantle");
        t.game.piece_mut(uid).unwrap().credits = 0;
        let ordinary = if guarded == "rd" {
            1. - 0.75f64.powi(3)
        } else {
            0.25
        };
        assert_eq!(danger(&t), 0.5 * ordinary);
    }
}

// splitRuns:124
#[test]
fn agenda_free_hq_and_growing_rd_compete_for_clicks() {
    let mut t = board(4);
    let slot = t
        .game
        .corp
        .hand
        .iter()
        .position(|p| p.id.name() == "offworld_office")
        .unwrap();
    let office = t.game.corp.hand.remove(slot);
    t.game.corp.discard.push(office);
    let slot = t
        .game
        .corp
        .deck
        .iter()
        .position(|p| p.id.name() == "hedge_fund")
        .unwrap();
    let fund = t.game.corp.deck.remove(slot);
    t.game.corp.hand.push(fund);
    t.rig("conduit");
    assert_eq!(
        profiles(&t),
        [
            (3, 1.),
            (2, 4. * (1. - 0.75f64.powi(2))),
            (1, 4. * (1. - 0.75f64.powi(3)))
        ]
    );
}

// splitRuns:136
#[test]
fn repeated_hq_breaches_cannot_respend_power() {
    let mut t = board(4);
    let uid = t.rig("the_twinning");
    t.game.piece_mut(uid).unwrap().power = 2;
    let miss = 0.75f64.powi(2);
    assert_eq!(
        profiles(&t),
        [(3, 4. - 3. * miss), (2, 4. - 2. * miss), (1, 4. - miss)]
    );
}

// splitRuns:146
#[test]
fn one_combined_budget_can_benefit_from_the_archives_approach() {
    let mut t = hidden(2);
    assert_eq!(profiles(&t), [(1, 1.)]);
    t.game.corp.credits = 8;
    assert_eq!(profiles(&t), []);
    t.rig("eru_ayase_pessoa");
    assert_eq!(profiles(&t), [(2, 1.)]);
}

fn attack_ready() -> Office {
    let mut t = Office::standard();
    t.game.corp.credits = 10;
    t.game.runner.credits = 4;
    let stolen = t.copy("send_a_message");
    t.game.runner.scored.push(stolen);
    t.game.runner.points = 3;
    t
}

fn selected(t: &mut Office) -> (&'static str, Option<String>) {
    t.own = inventory(t);
    let rig = t.game.rig.iter().map(|p| p.id).collect::<Vec<_>>();
    for id in rig {
        t.opponent.insert(id, 1);
    }
    let a = t.pick();
    (
        a.id.unwrap_or_else(|| panic!("unexpected {a:?}")).name(),
        a.server,
    )
}

// centralRoutes:49
#[test]
fn protect_the_exposed_approach_instead_of_adding_to_the_guarded_pile() {
    for (via, site) in [
        ("eru_ayase_pessoa", "archives"),
        ("beatriz_friere_gonzalez", "hq"),
    ] {
        let mut t = attack_ready();
        t.rig(via);
        t.live("palisade", "rd");
        t.top("send_a_message");
        t.add("palisade");
        assert_eq!(
            selected(&mut t),
            ("palisade", Some(site.to_owned())),
            "{via}"
        );
    }
}

// centralRoutes:62
#[test]
fn protect_rd_before_recycling_winning_prizes_unless_scoring_wins_now() {
    let action = |protected: bool, winning: bool| {
        let mut t = attack_ready();
        t.game.corp.deck.truncate(4);
        if winning {
            t.game.corp.points = t.game.goal - 1;
        }
        if protected {
            t.live("palisade", "rd");
        }
        t.add("palisade");
        let discarded = t.copy("fujii_asset_retrieval");
        t.game.corp.discard.push(discarded);
        t.add("fujii_asset_retrieval");
        t.add("moon_pool");
        t.add("false_lead");
        selected(&mut t)
    };
    assert_eq!(action(false, false), ("palisade", Some("rd".into())));
    assert_eq!(action(true, false).0, "false_lead");
    assert_eq!(action(false, true).0, "false_lead");
}

#[test]
fn another_hq_layer_is_only_urgent_if_it_closes_the_best_winning_turn() {
    use crate::tests::pilot::registered;
    use trace7_rules::id;
    let mut t = Office::standard();
    // All six cards must survive mandatory discard for the two visits
    // before installation to have the probability below.
    t.identity("nbn_the_world_is_yours");
    t.opponent = registered("boosted-runner");
    t.game.goal = 7;
    t.game.turn = 7;
    t.game.corp.credits = 14;
    t.game.runner.credits = 13;
    t.game.runner.points = 4;
    t.game.runner.clicks = 0;
    for print in ["cleaver", "unity", "mayfly"] {
        t.add(print);
    }
    for name in [
        "orbital_superiority",
        "public_trail",
        "offworld_office",
        "hedge_fund",
        "karuna",
        "offworld_office",
    ]
    .into_iter()
    .rev()
    {
        t.add(name);
    }
    for (name, site) in [
        ("palisade", "hq"),
        ("palisade", "hq"),
        ("karuna", "hq"),
        ("bran_1_0", "rd"),
        ("bran_1_0", "new"),
    ] {
        t.live(name, site);
    }
    t.put("funhouse", "remote1");
    t.rig("verbal_plasticity");
    t.rig("cleaver");
    // Pay a credit at each Palisade and four to break Karuna. A
    // Runner without a killer cannot soak two sets of four net damage.
    t.rig("carmen");
    t.opponent.insert(id("carmen").unwrap(), 1);
    t.game.runner.deck.clear();
    t.game.corp.deck.clear();
    for _ in 0..29 {
        t.top("sure_gamble");
    }
    for _ in 0..22 {
        t.top("hedge_fund");
    }
    for _ in 0..3 {
        t.top("offworld_office");
    }
    t.top("send_a_message");
    t.own = inventory(&t);
    // The Runner needs three points. At six credits per visit, HQ alone
    // gives two attempts at its three agendas. After installation a second
    // HQ run is too costly, but pairing HQ and R&D still wins outright on
    // the three-pointer or by finding two two-pointers across the piles.
    // The forecast also mixes over possible events in the listed deck.
    inspect(&t, |x| {
        let route = x.guard(x.server("hq"), x.credits);
        assert_eq!(route.mandatory_damage(), 0);
        assert_eq!(route.passages().next(), Some((0, 6.)));
    });
    let before = risk(&t);
    assert!(before >= 0.25);
    let after_split = (1. + 3. * 3. / 5.) / 26.;
    assert!(before - after_split < 0.15);
    let chosen = t.pick();
    assert_eq!(
        (chosen.id, chosen.server.as_deref()),
        (id("karuna").ok(), Some("remote1"))
    );

    // Removing the three-pointer leaves no comparable follow-up. Protect
    // HQ now instead of improving the scoring remote.
    let agenda = t
        .game
        .corp
        .deck
        .iter_mut()
        .find(|p| p.id == id("send_a_message").unwrap())
        .unwrap();
    agenda.id = id("hedge_fund").unwrap();
    t.own = inventory(&t);
    let chosen = t.pick();
    assert_eq!(
        (chosen.id, chosen.server.as_deref()),
        (id("karuna").ok(), Some("hq"))
    );
}
