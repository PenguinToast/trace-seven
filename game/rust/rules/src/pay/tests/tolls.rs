use super::*;
use crate::runner::Choice::{Confirm, Run};

fn setup(name: &str, site: &str) -> (Game, Action) {
    let mut g = table();
    let p = &mut g.runner.hand[0];
    p.id = crate::id(name).unwrap();
    let action = Action::Play {
        uid: p.uid,
        cost: p.id.card().cost.unwrap(),
    };
    let uid = put(&mut g, "cold_site_server");
    g.piece_mut(uid).unwrap().power = 1;
    if site != "hq" {
        let toll = g.server_mut("hq").unwrap().root.pop().unwrap();
        g.server_mut(site).unwrap().root.push(toll);
    }
    g.runner.clicks = 2;
    (g, action)
}

#[test]
fn event_funds_are_unavailable_before_initiation_and_refusal_does_not_reverse_play() {
    let (mut g, play) = setup("overclock", "rd");
    let uid = g.runner.hand[0].uid;
    g.runner.credits = 1;
    assert_eq!(g.offered_servers(&play).unwrap(), ["hq", "archives"]);
    g.runner.credits = 2;
    g.runner.clicks = 1;
    assert_eq!(g.offered_servers(&play).unwrap(), ["hq", "archives"]);
    g.runner.clicks = 2;
    assert_eq!(g.offered_servers(&play).unwrap(), ["hq", "rd", "archives"]);
    let observed = g.observe(Runner, &g.actions()).unwrap();
    let opening = observed.offers.iter().find_map(|a| a.run_start()).unwrap();
    assert_eq!(opening.run.credits, 5);
    assert!(observed.pending_run.is_none());
    g.apply(play).unwrap();
    assert!(matches!(g.runner_pending,Some(runner::Pending::Route{source,..}) if source == uid));
    assert_eq!(
        g.observe(Runner, &g.actions()).unwrap().pending_run,
        Some(*opening.run)
    );
    g.begin_recording();
    g.apply(Action::Runner(Run("rd".into()))).unwrap();
    let changes = |g: &Game| {
        g.activity()
            .events
            .iter()
            .filter_map(|entry| match entry.fact {
                crate::Occurrence::Counter {
                    card,
                    kind: crate::CounterKind::Credits,
                    delta,
                    ..
                } if card.uid == uid => Some(delta),
                _ => None,
            })
            .collect::<Vec<_>>()
    };
    assert_eq!(changes(&g), [5]);
    let mut g = restore(&g);
    assert!(matches!(g.runner_pending,Some(runner::Pending::RunToll{source,..}) if source==uid));
    assert_eq!(
        g.observe(Runner, &g.actions()).unwrap().pending_run,
        Some(*opening.run)
    );
    assert_eq!(g.piece(uid).unwrap().credits, 5);
    assert_eq!(ordinary(&g), 1);
    let mut paid = g.clone();
    paid.begin_recording();
    paid.apply(Action::Runner(Confirm(true))).unwrap();
    assert!(paid.run.is_some());
    assert_eq!(paid.runner.credits, 0);
    assert_eq!(paid.piece(uid).unwrap().credits, 5);
    assert!(changes(&paid).is_empty());
    g.begin_recording();
    g.apply(Action::Runner(Confirm(false))).unwrap();
    assert_eq!(changes(&g), [-5]);
    assert_eq!(g.runner.credits, 1);
    assert_eq!(g.runner.clicks, 1);
    assert!(g.this_turn.ran.is_empty() && g.run.is_none());
    assert!(g.runner.discard.iter().any(|p| p.uid == uid));
}

#[test]
fn the_run_event_blanks_an_identity_toll_only_while_resolving() {
    let (mut g, play) = setup("direct_access", "rd");
    g.corp.identity.id = crate::id("earth_station_sea_headquarters").unwrap();
    g.runner.credits = 1;
    let fee = |g: &Game| run::fees::quote(g, g.server("hq").unwrap()).credits;
    assert_eq!(fee(&g), 1);
    assert_eq!(g.offered_servers(&play).unwrap(), ["hq", "archives"]);
    g.apply(play).unwrap();
    g.apply(Action::Runner(Run("hq".into()))).unwrap();
    assert_eq!(g.runner.credits, 0);
    assert_eq!(g.this_turn.ran.servers(), ["hq"]);
    assert_eq!(fee(&g), 0);
    run::finish(&mut g).unwrap();
    g.settle().unwrap();
    // The identities stay blank until the event's final optional
    // shuffle resolves, including while that decision is suspended.
    assert_eq!(fee(&g), 0);
    g.apply(Action::Answer(false)).unwrap();
    assert_eq!(fee(&g), 1);
}

#[test]
fn the_first_run_event_refund_can_cover_a_click_toll_after_its_play() {
    let (mut g, play) = setup("chastushka", "hq");
    put(&mut g, "swift");
    g.runner.credits = 4;
    g.runner.clicks = 1;
    g.runner_state.this_turn.played_run = Some(g.serial);
    assert!(g.offered_servers(&play).unwrap().is_empty());
    let terms = view::action(&g, &play);
    assert_eq!(terms["secondary"], true);
    assert!(!terms["playWarningMessage"].is_null());
    g.runner_state.this_turn.played_run = None;
    assert_eq!(g.offered_servers(&play).unwrap(), ["hq"]);
    assert!(view::action(&g, &play)["playWarningMessage"].is_null());
    g.apply(play).unwrap();
    g.apply(Action::Runner(Confirm(true))).unwrap();
    assert_eq!(g.this_turn.ran.servers(), ["hq"]);
    assert_eq!(g.runner.clicks, 0);
    assert_eq!(g.runner.credits, 0);
}

#[test]
fn an_event_only_balance_preserves_pool_money_but_cannot_pay_a_toll() {
    let (mut g, play) = setup("chastushka", "hq");
    let companion = loaded(&mut g, "mystic_maemi", 4);
    g.runner.credits = 0;
    assert!(g.offered_servers(&play).unwrap().is_empty());
    g.piece_mut(companion).unwrap().credits = 1;
    g.runner.credits = 3;
    assert_eq!(g.offered_servers(&play).unwrap(), ["hq"]);
    assert!(view::action(&g, &play)["playWarningMessage"].is_null());
    g.apply(play).unwrap();
    if g.funding.is_some() {
        g.apply(Action::Funding(1)).unwrap();
    }
    g.apply(Action::Runner(Confirm(true))).unwrap();
    assert_eq!(g.this_turn.ran.servers(), ["hq"]);
    assert_eq!(g.piece(companion).unwrap().credits, 0);
    assert_eq!(g.runner.credits, 0);
}

#[test]
fn a_first_companion_reward_can_fund_a_toll_before_the_run_starts() {
    let (mut g, play) = setup("chastushka", "hq");
    loaded(&mut g, "mystic_maemi", 3);
    put(&mut g, "keiko");
    g.runner.credits = 0;
    g.runner_state.this_turn.companion = Some(g.serial);
    assert!(g.offered_servers(&play).unwrap().is_empty());
    g.runner_state.this_turn.companion = None;
    assert_eq!(g.offered_servers(&play).unwrap(), ["hq"]);
    g.apply(play).unwrap();
    assert_eq!(g.runner.credits, 1);
    g.apply(Action::Runner(Confirm(true))).unwrap();
    assert_eq!(g.this_turn.ran.servers(), ["hq"]);
    assert_eq!(g.runner.credits, 0);
}

#[test]
fn the_picker_requotes_the_toll_after_a_manual_event_payment() {
    let (mut g, play) = setup("overclock", "rd");
    let companion = loaded(&mut g, "mystic_maemi", 1);
    g.runner.credits = 1;
    g.manual_funding[Runner as usize] = true;
    assert!(g.offered_servers(&play).unwrap().contains(&"rd"));
    g.apply(play).unwrap();
    let mut spend_pool = restore(&g);
    let pick = Action::Runner(Run("rd".into()));
    g.apply(Action::Funding(1)).unwrap();
    let paid = view::action(&g, &pick);
    assert!(paid["playWarningMessage"].is_null());
    assert!(!paid["costExplanation"].is_null());
    g.apply(pick.clone()).unwrap();
    assert!(g.actions().contains(&Action::Runner(Confirm(true))));

    spend_pool.apply(Action::Funding(0)).unwrap();
    assert!(spend_pool.actions().contains(&pick));
    let warning = view::action(&spend_pool, &pick);
    assert_eq!(
        warning["playWarningMessage"]["args"]["1"]["args"]["0"]["key"],
        "{0}₡"
    );
    assert_eq!(
        warning["playWarningMessage"]["args"]["1"]["args"]["0"]["args"]["0"],
        1
    );
    assert_eq!(warning["secondary"], true);
    spend_pool.apply(pick).unwrap();
    assert_eq!(spend_pool.actions(), [Action::Runner(runner::Choice::Pass)]);
    spend_pool
        .apply(Action::Runner(runner::Choice::Pass))
        .unwrap();
    assert!(spend_pool.this_turn.ran.is_empty() && spend_pool.run.is_none());
    assert_eq!(spend_pool.piece(companion).unwrap().credits, 1);
}

#[test]
fn both_payment_observers_finish_before_the_suspended_toll() {
    let (mut g, play) = setup("chastushka", "hq");
    loaded(&mut g, "mystic_maemi", 3);
    let bonus = put(&mut g, "keiko");
    let bank = put(&mut g, "the_twinning");
    g.runner.credits = 0;
    g.apply(play).unwrap();
    let mut alternate = restore(&g);
    for (game, first) in [(&mut g, bonus), (&mut alternate, bank)] {
        game.apply(Action::Runner(runner::Choice::Order(first)))
            .unwrap();
        assert_eq!(game.piece(bank).unwrap().power, 1);
        assert_eq!(game.runner.credits, 1);
        game.apply(Action::Runner(Confirm(true))).unwrap();
        assert_eq!(game.this_turn.ran.servers(), ["hq"]);
        assert_eq!(game.runner.credits, 0);
    }
}
