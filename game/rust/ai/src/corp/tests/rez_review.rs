//! tests/ai/corpRezReview.test.ts. Turn timing and public budgets are
//! varied independently. No private Runner cards go into the forecast.
use super::office::{Office, pool};
use crate::{Seat, decide};
use trace7_rules::observation::OfferKind;
use trace7_rules::{
    Action,
    Side::{Corp, Runner},
    Uid, id,
    observation::Offer,
};

fn first(t: &mut Office, credits: i16, listed: &str) -> Offer {
    t.game.corp.clicks = 2;
    t.game.corp.credits = credits;
    t.game.runner.credits = 6;
    t.opponent = pool(&[(listed, 1), ("sure_gamble", 8)]);
    // The reference requests only basic actions.
    let mut v = t.observe();
    v.offers
        .retain(|a| !matches!(a.kind, OfferKind::Rez | OfferKind::Ability));
    let i = decide(&v, &t.memory, t.context()).unwrap().index;
    v.offers.swap_remove(i)
}

fn centrals() -> Office {
    let mut t = Office::new();
    for site in ["hq", "rd"] {
        t.live("palisade", site);
    }
    t
}

#[test]
fn first_remote_layer_survives_visible_ice_removal() {
    // A listed removal tool can be drawn, installed and used on the
    // scoring window. The lock should survive even that first reply.
    for (listed, installed) in [
        ("diesel", false),
        ("arruaceiras_crew", false),
        ("arruaceiras_crew", true),
    ] {
        let mut t = centrals();
        let cheap = t.add("flyswatter");
        let strong = t.add("palisade");
        t.add("send_a_message");
        if installed {
            t.rig(listed);
        } else {
            let copy = t.copy(listed);
            t.game.runner.deck.push(copy);
        }
        let a = first(&mut t, 6, listed);
        assert_eq!(a.server.as_deref(), Some("new"), "{a:?}");
        assert_eq!(
            a.card,
            t.handle(if listed == "diesel" { cheap } else { strong }),
            "{listed}, installed={installed}"
        );
    }
}

#[test]
fn a_listed_breaker_changes_the_first_layer_without_seeing_the_grip() {
    for breaker in ["unity", "gauss"] {
        let mut t = centrals();
        let gate = t.add("afshar");
        let wall = t.add("palisade");
        t.add("send_a_message");
        for _ in 0..4 {
            t.add("sure_gamble");
        }
        let a = first(&mut t, 6, breaker);
        assert_eq!(a.server.as_deref(), Some("new"), "{a:?}");
        assert_eq!(
            a.card,
            t.handle(if breaker == "unity" { wall } else { gate }),
            "{breaker}"
        );
    }
}

#[test]
fn a_visible_rez_surcharge_can_prevent_installing_and_advancing() {
    for ward in [false, true] {
        let mut t = Office::new();
        let ice = t.put("palisade", "new");
        let agenda = t.add("offworld_office");
        if ward {
            t.rig("fransofia_ward");
        }
        let a = first(&mut t, 4, "fransofia_ward");
        assert_eq!(
            a.card == t.handle(agenda) && a.server == Some(t.site(ice)),
            !ward,
            "{a:?}"
        );
    }
}

#[test]
fn reclaim_a_dormant_server_for_a_score_but_leave_a_working_engine_alone() {
    for working in [false, true] {
        let mut t = Office::new();
        let ice = t.live("palisade", "new");
        let site = t.site(ice);
        if working {
            t.live("wage_workers", &site);
        } else {
            t.put("wage_workers", &site);
        }
        let agenda = t.add("offworld_office");
        let a = first(&mut t, 10, "unity");
        assert_eq!(
            a.card == t.handle(agenda) && a.server == Some(site),
            !working,
            "{a:?}"
        );
    }
}

pub(super) fn attack(t: &mut Office, site: &str) {
    t.game.active = Runner;
    t.game.side = Runner;
    t.game.runner.clicks = 5;
    t.apply(Action::Run(site.into()));
}

fn approach(t: &mut Office, ice: Uid) {
    attack(t, &t.site(ice));
    for _ in 0..10 {
        if t.game.side == Corp
            && t.observe()
                .offers
                .iter()
                .any(|a| a.kind == "rez" && a.card == t.handle(ice))
        {
            return;
        }
        t.apply(Action::Continue);
    }
    panic!("no rez opportunity {:?}", t.game.actions())
}

fn defends(t: &Office, source: Option<&str>) -> bool {
    let mut v = t.observe();
    let run = v.run.as_mut().unwrap();
    run.source = source.map(|s| id(s).unwrap());
    assert!(v.offers.iter().any(|a| a.kind == "continue"));
    assert!(v.offers.iter().any(|a| a.kind == "rez"));
    let i = decide(&v, &t.memory, t.context()).unwrap().index;
    v.offers[i].kind != "continue"
}

#[test]
fn defending_a_diversion_must_leave_the_next_scores_advancements_funded() {
    let mut t = Office::listed(&[("sure_gamble", 8)]);
    let guard = t.live("palisade", "new");
    let agenda = t.put("melies_city_luxury_line", &t.site(guard));
    t.game.piece_mut(agenda).unwrap().advancement = 2;
    let other = t.put("scatter_field", "hq");
    t.add("send_a_message");
    t.game.corp.credits = 3;
    approach(&mut t, other);
    assert!(!defends(&t, None));
    t.game.runner.points = t.game.goal - 3;
    assert!(defends(&t, None));
    t.game.runner.points = 0;
    let income = t.live("nico_campaign", "new");
    t.game.piece_mut(income).unwrap().credits = 9;
    t.game.corp.credits = 3;
    assert!(defends(&t, None));
}

#[test]
fn last_run_frees_the_remote_reserve_but_still_checks_replacement_click_and_break_costs() {
    let mut t = Office::listed(&[("cleaver", 1), ("sure_gamble", 8)]);
    let guard = t.put("ballista", "new");
    t.put("superconducting_hub", &t.site(guard));
    let central = t.put("maskirovka", "hq");
    let prize = t.add("offworld_office");
    t.game.corp.credits = 6;
    approach(&mut t, central);
    t.game.runner.clicks = 0;
    assert!(defends(&t, None));
    t.game.corp.credits -= 1;
    assert!(!defends(&t, None));
    t.game.corp.credits += 1;
    t.game.runner.clicks += 1;
    assert!(!defends(&t, None));
    t.game.runner.points = t.game.goal - 2;
    assert!(defends(&t, None));
    assert!(!defends(&t, Some("beatriz_friere_gonzalez")));
    t.game.runner.clicks -= 1;
    let hand = &mut t.game.corp.hand;
    let p = hand.remove(hand.iter().position(|p| p.uid == prize).unwrap());
    t.game.corp.discard.push(p);
    t.add("melies_city_luxury_line");
    assert!(!defends(&t, None));
    t.add("offworld_office");
    t.rig("cleaver");
    assert!(!defends(&t, None));
}

fn remote(t: &mut Office) -> (Uid, Uid, Uid) {
    let inner = t.put("afshar", "new");
    let site = t.site(inner);
    let outer = t.put("palisade", &site);
    let prize = t.put("off_the_books", &site);
    (inner, outer, prize)
}

fn run_remote(t: &mut Office, inner: Uid, bank: i16) {
    t.game.corp.credits = bank;
    attack(t, &t.site(inner));
    t.ai_both_until(100, |t| t.game.run.is_none());
}

#[test]
fn reserve_the_inner_stop_even_when_the_outer_break_would_cost_the_full_rez_price() {
    for bank in [3, 6] {
        let mut t = Office::listed(&[("cleaver", 1), ("sure_gamble", 8)]);
        let (inner, outer, prize) = remote(&mut t);
        let site = t.site(inner);
        t.rig("cleaver");
        t.game.runner.credits = 6;
        run_remote(&mut t, inner, bank);
        assert_eq!(t.site(prize), site);
        assert!(t.piece(inner).rezzed);
        assert_eq!(t.piece(outer).rezzed, bank == 6);
    }
}

fn defend(answer: &str, bank: i16, spent: bool) -> [bool; 2] {
    let mut t = Office::listed(&[
        ("self_modifying_code", 1),
        ("gauss", 1),
        (answer, 1),
        ("sure_gamble", 8),
    ]);
    let (inner, outer, _) = remote(&mut t);
    t.rig("gauss");
    t.rig("self_modifying_code");
    let mut p = t.copy(answer);
    if spent {
        p.faceup = true;
        t.game.runner.discard.push(p);
    } else {
        t.game.runner.deck.push(p);
    }
    t.game.runner.credits = 8;
    run_remote(&mut t, inner, bank);
    [t.piece(outer).rezzed, t.piece(inner).rezzed]
}

#[test]
fn reserve_the_last_three_credits_for_an_unbreakable_inner_ice() {
    assert_eq!(defend("cleaver", 3, false), [false, true]);
    assert_eq!(defend("cleaver", 6, false), [true, true]);
}

#[test]
fn only_a_searchable_listed_decoder_makes_the_inner_layer_unreliable() {
    assert_eq!(defend("unity", 3, false), [true, false]);
    assert_eq!(defend("unity", 3, true), [false, true]);
}

fn tax(t: &Office, site: &str) -> f64 {
    let v = t.game.observe(Corp, &t.game.actions()).unwrap();
    let x = Seat::new(&v, &t.memory, t.context());
    x.guard(x.server(site), i64::from(t.game.corp.credits)).tax
}

#[test]
fn a_forfeit_rez_checks_sacrifices_once_and_keeps_the_paid_defense() {
    for print in ["archer", "enforcer_1_0"] {
        let mut t = Office::standard();
        let ice = t.put(print, "new");
        let site = t.site(ice);
        let mut safe = t.copy("word_on_the_street");
        safe.faceup = true;
        t.game.corp.scored.push(safe);
        assert_eq!(tax(&t, &site), 0., "{print}");
        let mut cost = t.copy("hostile_takeover");
        cost.faceup = true;
        let uid = cost.uid;
        t.game.corp.scored.push(cost);
        assert!(tax(&t, &site) > 0., "{print}");
        approach(&mut t, ice);
        t.choose(|a| a.kind == "rez");
        if !t.piece(ice).rezzed {
            let key = t.handle(uid);
            t.choose(|a| a.card == key);
        }
        assert!(t.piece(ice).rezzed);
        assert_eq!(t.game.corp.scored.len(), 1);
        assert_eq!(t.game.corp.scored[0].id.name(), "word_on_the_street");
        assert!(tax(&t, &site) > 0., "{print}");
    }
}

#[test]
fn credit_alone_cannot_pay_a_harmonic_rez() {
    let mut t = Office::standard();
    let donor = t.put("pulse", "rd");
    t.put("bloop", "hq");
    assert_eq!(tax(&t, "hq"), 0.);
    approach(&mut t, donor);
    t.choose(|a| a.kind == "rez");
    assert!(t.piece(donor).rezzed);
    assert!(tax(&t, "hq") > 0.);
}

#[test]
fn passing_a_bypassed_layer_still_costs_grip_only_if_the_corp_can_rez_it() {
    use crate::corp::defense::Layer;
    let mut t = Office::standard();
    t.put("kakugo", "rd");
    t.game.runner.credits = 5;
    for shield in [false, true] {
        if shield {
            t.rig("guru_davinder");
        }
        let v = t.observe();
        let s = Seat::new(&v, &t.memory, t.context());
        let rd = s.server("rd");
        let skipped = [&rd.ice[0]];
        let change = Layer::DuringRun {
            approaches: &skipped,
            skipped: &skipped,
        };
        assert_eq!(s.price_defense(rd, 0, change, None).passage, 0);
        let wall = s.price_defense(rd, 12, change, None);
        assert!(!wall.stop);
        assert_eq!(wall.passage, i64::from(!shield));
        assert_eq!(wall.damage, wall.passage);
    }
}

#[test]
fn declarations_keep_a_stop_out_of_the_visible_rigs_reach() {
    for (print, tools, mask) in [
        ("chimera", ["carmen", "unity"], 1),
        ("chimera", ["corroder", "carmen"], 4),
        ("lycian_multi_munition", ["carmen", "unity"], 1),
    ] {
        let mut t = Office::standard();
        for tool in tools {
            t.rig(tool);
        }
        t.game.runner.credits = 10;
        t.game.corp.credits = 10;
        let ice = t.put(print, "rd");
        t.game.active = Runner;
        t.game.side = Runner;
        t.game.phase = trace7_rules::Phase::Action;
        t.apply(Action::Run("rd".to_owned()));
        for _ in 0..8 {
            if let Some(rez) = t
                .game
                .actions()
                .into_iter()
                .find(|a| matches!(a, Action::Rez { uid, .. } if *uid == ice))
            {
                t.apply(rez);
                break;
            }
            t.pass();
        }
        let mut v = t.observe();
        v.offers.reverse();
        let reversed = decide(&v, &t.memory, t.context()).unwrap().index;
        assert_eq!(
            v.offers[reversed].ice_types,
            Some(mask),
            "{print} {:?}",
            v.offers
        );
        assert_eq!(t.step().ice_types, Some(mask), "{print}");
        let v = t.observe();
        let layer = &v.servers.iter().find(|s| s.id == "rd").unwrap().ice[0];
        let (end, dormant) = layer.subs.split_last().unwrap();
        assert_eq!(end.effect.end, Some("run"));
        assert!(dormant.iter().all(|r| r.effect.safe_to_fire));
        t.ai_both_until(32, |t| t.game.run.is_none());
        assert!(t.game.this_turn.successful.is_empty());
    }
}
