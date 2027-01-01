use super::*;
use trace7_rules::{run::live_subroutines, runner::Choice};

// tests/engine/outcomesRunnerEvents.test.ts:74. The counter spend can be
// recorded on a different decision from the actual change of host.
#[test]
fn spree_moves_hush_before_echo_fires_and_the_corp_sees_one_power_spend() {
    let mut t = Table::position(json!({
        "id":"quoted", "target":{"kind":"points"}, "side":"runner", "clicks":4,
        "corp":{"identity":"the_syndicate_profit_over_principle","credits":30,"deck":["hedge_fund"]},
        "runner":{"identity":"the_catalyst_convention_breaker","credits":30,
            "hand":["hush","spree"],"deck":["sure_gamble"]},
        "servers":[{"id":"rd","ice":["palisade"]},{"id":"hq","ice":[{"id":"echo","counters":{"power":1}}]}]
    }));
    let g = t.game.trusted_game();
    let palisade = &g.server("rd").unwrap().ice[0];
    let echo = &g.server("hq").unwrap().ice[0];
    assert!(palisade.rezzed && echo.rezzed);
    assert_eq!(live_subroutines(g, echo).count(), 1);
    let (old, target) = (palisade.uid, echo.uid);
    let (hush, spree) = (g.runner.hand[0].uid, g.runner.hand[1].uid);
    t.choose(|a| matches!(a,Action::Install {uid,..} if *uid == hush));
    t.step(Action::Runner(Choice::Host(old)));
    assert_eq!(t.game.trusted_game().piece(hush).unwrap().host, Some(old));
    t.choose(|a| matches!(a,Action::Play {uid,..} if *uid == spree));
    t.step(Action::Runner(Choice::Run("hq".into())));
    let ability = Action::Ability {
        uid: spree,
        index: 0,
    };
    for _ in 0..12 {
        if t.game.trusted_game().window() == Some("approach-ice")
            && t.game.menu(Runner).contains(&ability)
        {
            break;
        }
        t.apply(Action::Continue);
    }
    let g = t.game.trusted_game();
    assert_eq!(g.window(), Some("approach-ice"));
    let source = g.piece(spree).unwrap();
    assert_eq!(source.power, 3);
    let handle = g.handle(source);
    t.apply(ability);
    if t.game.menu(Runner).contains(&Action::Select(hush)) {
        t.apply(Action::Select(hush));
    }
    if t.game.menu(Runner).contains(&Action::Select(target)) {
        t.apply(Action::Select(target));
    }
    assert_eq!(
        t.game.trusted_game().piece(hush).unwrap().host,
        Some(target)
    );
    let g = t.game.trusted_game();
    assert_eq!(live_subroutines(g, g.piece(target).unwrap()).count(), 0);
    for _ in 0..32 {
        if t.game.trusted_game().run.is_none() {
            break;
        }
        t.apply(Action::Continue);
    }
    let g = t.game.trusted_game();
    assert!(g.run.is_none());
    assert_eq!(g.this_turn.successful.servers(), ["hq"]);
    let debits: Vec<_> = t
        .frames
        .iter()
        .flat_map(|f| {
            f.seats[Corp as usize]["boardReceipts"]
                .as_array()
                .into_iter()
                .flatten()
        })
        .filter(|r| r["kind"] == "counter" && r["uid"] == handle)
        .filter_map(|r| r["amount"].as_i64().filter(|n| *n < 0))
        .collect();
    assert_eq!(debits, [-1]);
}

// tests/engine/actionCardsAudit.test.ts:174. A public reveal leaves the
// installed agenda unrezzed, even after all the choices have been restored.
#[test]
fn trust_operation_reveals_the_unrezzable_agenda_to_the_runner_and_pays_hyoubu() {
    let mut t = Table::position(json!({
        "id":"quoted","side":"corp","clicks":3,"target":{"kind":"points"},
        "corp":{"identity":"hyoubu_institute_absolute_clarity","credits":20,
            "hand":["trust_operation"],"discard":["offworld_office"],"deck":["hedge_fund"]},
        "runner":{"identity":"the_catalyst_convention_breaker","credits":20,"tags":1}
    }));
    let g = t.game.trusted_game();
    let agenda = g.corp.discard[0].uid;
    let before = g.corp.credits;
    let cost = g.corp.hand[0].id.card().cost.unwrap();
    t.choose(|a| matches!(a, Action::Play { .. }));
    for _ in 0..6 {
        let g = t.game.trusted_game();
        if g.installed().any(|p| p.uid == agenda) {
            break;
        }
        let options = t.game.menu(g.side);
        let next = options
            .iter()
            .find(|a| matches!(a,Action::Select(uid) | Action::Install { uid,.. } if *uid==agenda))
            .unwrap_or_else(|| panic!("missing archive install in {options:?}"));
        t.apply(next.clone());
    }
    let g = t.game.trusted_game();
    let card = g.installed().find(|p| p.uid == agenda).unwrap();
    assert!(!card.rezzed);
    assert_eq!(g.corp.credits, before - cost + 1);
    let reveals: Vec<_> = t
        .frames
        .iter()
        .flat_map(|f| {
            f.seats[Runner as usize]["events"]
                .as_array()
                .into_iter()
                .flatten()
        })
        .filter(|r| r["kind"] == "reveal")
        .collect();
    assert_eq!(reveals.len(), 1);
    assert_eq!(reveals[0]["ids"], json!(["offworld_office"]));
    assert_eq!(reveals[0]["side"], "corp");
}

// tests/engine/actionCardsAudit.test.ts:154. Install during the first run,
// resolve the event before the delayed trash, and break on the second run.
#[test]
fn arissana_can_keep_a_breaker_for_the_follow_up_and_owns_the_eventual_trash() {
    for (print, server, ice) in [
        ("aircheck", "remote1", vec!["ablative_barrier"]),
        (
            "always_have_a_backup_plan",
            "hq",
            vec!["ablative_barrier", "kessleroid"],
        ),
    ] {
        let identity = "arissana_rocha_nahu_street_artist";
        let mut t = Table::position(json!({
            "id":"quoted","side":"runner","clicks":3,"target":{"kind":"points"},
            "corp":{"identity":"the_syndicate_profit_over_principle","credits":20,"deck":["hedge_fund"]},
            "runner":{"identity":identity,"credits":20,"hand":[print,"cleaver"]},
            "servers":[{"id":server,"ice":ice}]
        }));
        let g = t.game.trusted_game();
        let event = g.runner.hand[0].uid;
        let breaker = g.runner.hand[1].uid;
        let source = g.runner.identity.uid;
        t.choose(|a| matches!(a,Action::Play{uid,..} if *uid==event));
        t.step(Action::Runner(Choice::Run("hq".into())));
        let mut broke = false;
        for _ in 0..70 {
            let g = t.game.trusted_game();
            if g.run.is_none() && g.runner.discard.iter().any(|p| p.uid == breaker) {
                break;
            }
            let menu = t.game.menu(g.side);
            let next = menu
                .iter()
                .find(|a| match a {
                    Action::Ability { uid, .. } => *uid == source && g.this_turn.ran.len() == 1,
                    Action::Runner(Choice::Pick(uid)) => *uid == breaker,
                    Action::Encounter(RunChoice::Order(uid) | RunChoice::OrderPart(uid, _)) => {
                        *uid == event
                    }
                    Action::Runner(Choice::Confirm(true)) | Action::Answer(true) => true,
                    Action::Runner(Choice::Run(s)) => s == server,
                    Action::Encounter(RunChoice::FullBreak { uid, .. }) => {
                        g.this_turn.ran.len() == 2 && *uid == breaker
                    }
                    _ => false,
                })
                .or_else(|| menu.iter().find(|a| **a == Action::Continue))
                .or_else(|| (menu.len() == 1).then(|| &menu[0]))
                .unwrap_or_else(|| panic!("{print} {:?}: {menu:?}", g.this_turn.ran.servers()));
            if matches!(next, Action::Encounter(RunChoice::FullBreak { .. })) {
                broke = true;
            }
            t.apply(next.clone());
        }
        let g = t.game.trusted_game();
        assert_eq!(g.this_turn.ran.servers(), ["hq", server], "{print}");
        assert!(broke, "{print}");
        assert_eq!(
            g.this_turn
                .successful
                .servers()
                .iter()
                .filter(|s| *s == server)
                .count(),
            1,
            "{print}"
        );
        assert!(g.runner.discard.iter().any(|p| p.uid == breaker), "{print}");
        let trash: Vec<_> = t
            .frames
            .iter()
            .flat_map(|f| {
                f.seats[Corp as usize]["events"]
                    .as_array()
                    .into_iter()
                    .flatten()
            })
            .filter(|e| e["kind"] == "trash" && e["id"] == "cleaver")
            .collect();
        assert_eq!(trash.len(), 1, "{print}");
        assert_eq!(trash[0]["cause"]["id"], identity, "{print}: {:?}", trash[0]);
    }
}
