//! tests/ai/runnerTags.test.ts
use super::*;

#[test]
fn fund_the_whole_clear_before_spending_an_events_entry_cost_on_one_tag() {
    let mut p = access_position(json!({
        "clicks":3,"runner":{"tags":3,"credits":2,"hand":["strike_fund","carmen","mutual_favor"]},
        "rig":["telework_contract"]
    }));
    p.opponent = List::from([(id("predictive_planogram").unwrap(), 2)]);
    assert_eq!(p.pick().id, id("strike_fund").ok());
}

#[test]
fn protect_resources_and_untagged_actions_but_skip_a_clear_with_no_exposure() {
    let choice = |hand: Vec<&str>, discard: Vec<&str>, rig: Vec<&str>, title: &str, count| {
        let mut p = access_position(json!({
            "clicks":1,"runner":{"tags":1,"credits":2,"hand":hand,"discard":discard},
            "rig":rig
        }));
        p.opponent = List::from([(id(title).unwrap(), count)]);
        p.pick().kind == "remove-tag"
    };
    assert!(!choice(vec![], vec![], vec![], "hedge_fund", 3));
    assert!(choice(vec![], vec![], vec![], "end_of_the_line", 1));
    assert!(choice(
        vec!["eye_for_an_eye"],
        vec![],
        vec![],
        "hedge_fund",
        3
    ));
    assert!(!choice(
        vec![],
        vec!["eye_for_an_eye"],
        vec![],
        "hedge_fund",
        3
    ));
    assert!(choice(vec![], vec![], vec!["red_team"], "hedge_fund", 3));
    assert!(!choice(vec!["red_team"], vec![], vec![], "hedge_fund", 3));
}

#[test]
fn price_a_scorable_tag_punishment_even_when_the_only_copy_is_a_known_install() {
    let agenda = id("orbital_superiority").unwrap();
    let risk = |adv: u8, credits: i16, known: bool, discarded: bool| {
        let mut setup = json!({"corp":{"credits":credits}});
        if discarded {
            setup["corp"]["discard"] = json!([agenda.name()]);
        } else {
            setup["servers"] = json!([{"id":"remote1","root":[{"id":agenda.name(),"counters":{"advancement":adv}}]}]);
        }
        let mut p = access_position(setup);
        p.opponent = List::from([(agenda, 1)]);
        if discarded {
            p.game.corp.discard[0].faceup = true;
        }
        let v = p.observe();
        let memory = &mut p.memory.knowledge;
        if known {
            let slot = &v.servers.iter().find(|s| s.id == "remote1").unwrap().root[0];
            memory.observed_roots().insert(slot.uid.clone(), agenda);
        }
        memory.observe(&v, ARCHITECT, true);
        Seat::new(&v, &p.memory, p.context()).tag_damage(1)
    };
    assert_eq!(risk(0, 30, false, false), 0);
    assert_eq!(risk(1, 2, false, false), 0);
    assert_eq!(risk(1, 3, false, false), 4);
    assert_eq!(risk(1, 3, true, false), 4);
    assert_eq!(risk(1, 3, false, true), 0);
}

// tests/ai/taggedAccess.test.ts
#[test]
fn avoid_lethal_retaliation_unless_the_breach_can_win_or_remove_its_source() {
    let team = "reboot_dedicated_response_team";
    let surcharge = "encryption_protocol";
    for (site, agenda, cash, trash) in [
        ("archives", false, 5, false),
        ("archives", true, 5, false),
        ("remote1", false, 5, true),
        ("remote1", false, 4, false),
    ] {
        let mut p = access_position(json!({
            "clicks":1,
            "runner":{"tags":1,"hand":["sure_gamble"],"credits":cash,"scored":["project_vitruvius","project_vitruvius"]},
            "corp":if agenda{json!({"discard":["project_atlas"]})}else{json!({"deck":["project_atlas"]})},
            "servers":[{"id":"remote1","root":[{"id":team,"rezzed":true}]},
                       {"id":"remote2","root":[{"id":surcharge,"rezzed":true}]}]
        }));
        if agenda {
            p.game.corp.discard[0].faceup = true;
        }
        p.opponent = List::from(
            [
                (team, 1),
                (surcharge, 1),
                ("project_atlas", 1),
                ("hedge_fund", 8),
            ]
            .map(|(name, n)| (id(name).unwrap(), n)),
        );
        assert_eq!(p.game.goal - p.game.runner.points, 2);
        p.apply(Action::Run(site.into()));
        settle(&mut p);
        assert_eq!(
            p.game.winner,
            agenda.then_some(Runner),
            "{site} {agenda} {cash}"
        );
        assert_eq!(
            p.game.successful.servers().iter().any(|s| s == site),
            agenda || trash,
            "{site} {agenda} {cash}"
        );
        assert_eq!(
            p.game.corp.discard.iter().any(|c| c.id.name() == team),
            trash,
            "{site} {agenda} {cash}"
        );
    }
}

#[test]
fn stored_credits_make_a_cheap_resource_worth_protecting() {
    for (stored, protect) in [(1, false), (9, true)] {
        let mut p = access_position(json!({
            "clicks":1, "runner":{"tags":1,"credits":2},
            "rig":[{"id":"telework_contract","counters":{"credit":stored}}]
        }));
        p.opponent = List::from([(id("hedge_fund").unwrap(), 3)]);
        assert_eq!(p.pick().kind == "remove-tag", protect);
    }
}

#[test]
fn a_stolen_returnable_agenda_puts_a_point_at_risk_until_the_tag_is_cleared() {
    for (agenda, exposed) in [("oracle_thinktank", true), ("post_truth_dividend", false)] {
        let mut p = access_position(json!({
            "clicks":1,"runner":{"tags":1,"credits":2,"hand":[],"scored":[agenda]}
        }));
        p.opponent = List::from([(id("hedge_fund").unwrap(), 3), (id(agenda).unwrap(), 1)]);
        assert_eq!(p.pick().kind == "remove-tag", exposed);
    }
}
