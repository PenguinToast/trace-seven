//! Use a fresh authenticated position after every move. Carry only the
//! per-viewer anchors the live timeline retains across a suspended choice.
use super::*;
use crate::native::matches::{
    receipts::Anchors,
    selective::{binding, encounter},
    timing::Timing,
    wire,
};
use trace7_live::manual::{
    Action, Activity, RunChoice,
    Side::{Corp, Runner},
    view,
};

mod afterimage;
mod agenda_audit;
mod asset_audit;
mod avoidance;
mod cascades;
mod continuations;
mod gain_audit;
mod heist;
mod history;
mod history_links;
mod ice_identity;
mod ice_targets;
mod interactions;
mod ledger;
mod operation_modes;
mod payment_audit;
mod prior;
mod program_install;
mod resource_information;
mod roots;
mod rulings;
mod run_path;
mod runner_events;
mod stat_changes;
mod temporary_ice;
mod ui_contracts;
mod ui_sources;

struct Frame {
    seats: [Value; 2],
    observers: Option<[Value; 2]>,
}

impl Frame {
    fn view(&self, viewer: &str) -> Value {
        if let Some(observers) = &self.observers
            && matches!(viewer, "public" | "omni")
        {
            return observers[usize::from(viewer == "omni")].clone();
        }
        perspective::project(&self.seats, viewer).unwrap()
    }
}

struct Table {
    game: ManualMatch,
    timing: Option<Timing>,
    frames: Vec<Frame>,
    links: [Anchors; 2],
    tracks: Option<Box<crate::native::matches::timeline::Tracks>>,
}

impl Table {
    fn new(game: ManualMatch) -> Self {
        Self {
            game,
            timing: None,
            frames: Vec::new(),
            links: Default::default(),
            tracks: None,
        }
    }
    fn position(data: Value) -> Self {
        Self::new(ManualMatch::from_puzzle(&data).unwrap())
    }
    /// Capture policy passes in the same checkpoint as the move that caused
    /// them, as the live timeline does when comparing old and new stats.
    fn smart(&mut self) {
        let policy = Timing::smart();
        policy.configure(&mut self.game);
        self.timing = Some(policy);
    }
    fn apply(&mut self, a: Action) {
        self.apply_in(a, binding(&self.game));
    }
    fn apply_in(&mut self, a: Action, at: Binding<'_>) {
        self.submit(a, at, None);
    }
    fn submit(&mut self, a: Action, at: Binding<'_>, selection: Option<(&str, &[String])>) {
        self.commit(a, at, |game, actor, i| {
            if let Some((ice, rows)) = selection {
                game.apply_break(actor, game.revision(), i, ice, rows)
                    .unwrap();
            } else {
                game.apply(actor, game.revision(), i).unwrap();
            }
        });
    }
    fn commit(
        &mut self,
        a: Action,
        mut at: Binding<'_>,
        execute: impl FnOnce(&mut ManualMatch, trace7_live::manual::Side, usize),
    ) {
        let game = &mut self.game;
        let g = game.trusted_game();
        let actor = g.side;
        let menu = game.menu(actor);
        let i = menu
            .iter()
            .position(|x| *x == a)
            .unwrap_or_else(|| panic!("{a:?} in {menu:?}"));
        let offer = view::action(g, &a);
        let slots = Slots::capture(game);
        game.begin_recording();
        execute(game, actor, i);
        if let Some(policy) = &mut self.timing {
            policy.settle_move(game, Some(actor)).unwrap();
        }
        at.step = game.revision() as u32;
        self.checkpoint(at, None, &slots, actor, offer["kind"].as_str().unwrap());
    }

    fn checkpoint(
        &mut self,
        at: Binding<'_>,
        parent: Option<&trace7_live::manual::Frame>,
        slots: &Slots,
        actor: Side,
        kind: &str,
    ) -> trace7_live::manual::Frame {
        let game = &mut self.game;
        let (bytes, _) = at
            .save_step(game, game.trusted_game().activity(), parent)
            .unwrap();
        assert_eq!(
            trace7_live::manual::Frame::is_delta(&bytes),
            parent.is_some()
        );
        if parent.is_some() {
            assert!(at.open_step(&bytes, None).is_err());
        }
        let frame = at.open_step(&bytes, parent).unwrap();
        let (resumed, activity) = at.resume_step::<Activity>(&frame).unwrap();
        assert_eq!(game.trusted_game().activity(), &activity);
        let render = |game: &ManualMatch, mut facts: Events| {
            facts.bind_slots(slots);
            facts.anchors = self.links.clone();
            if let Some(prev) = self.frames.last() {
                facts.offsets(&prev.seats)
            }
            let mut next = [Anchors::default(), Anchors::default()];
            let mut sparse = self.tracks.is_some();
            let frames = SIDES.map(|seat| {
                let mut board = board::view(game, seat);
                let projected = facts.project(game, seat, actor, kind, &mut board);
                sparse |= projected.sparse;
                next[seat as usize] = projected.anchors;
                board
            });
            let (observers, tracks) = sparse
                .then(|| {
                    crate::native::matches::timeline::test_tracks(
                        game,
                        facts,
                        actor,
                        kind,
                        &frames,
                        self.tracks.as_deref(),
                    )
                })
                .unzip();
            (frames, next, observers, tracks)
        };
        let (current, _, watchers, _) = render(game, Events::capture(game));
        let (restored, links, observers, tracks) =
            render(&resumed, Events::derive(&resumed, &activity));
        assert_eq!(watchers, observers);
        self.tracks = tracks;
        assert_eq!(game.revision(), resumed.revision());
        // Ad-hoc puzzles can adopt the fixture seed at their first checkpoint.
        // Check executable siblings only once the handles have the same binding.
        if !self.frames.is_empty() || kind == "opening" {
            wire::transitions(game, &resumed, &at);
        }
        for seat in SIDES {
            assert_eq!(game.menu(seat), resumed.menu(seat), "menu after {kind}");
            let before = &current[seat as usize];
            let after = &restored[seat as usize];
            wire::checkpoint("live", game, self.timing.as_ref(), seat, before);
            wire::checkpoint("restored", &resumed, self.timing.as_ref(), seat, after);
            if self.frames.is_empty() && kind != "opening" {
                // Standalone puzzle fixtures may enter under an ad-hoc
                // seed, then adopt the shared test binding. Verify their
                // receipts here, then every handle once bound. Full games
                // start with their real opening binding and check all steps.
                for field in [
                    "boardReceipts",
                    "resources",
                    "events",
                    "clickChanges",
                    "statChanges",
                    "archivesRevealed",
                    "logMessages",
                    "log",
                ] {
                    assert_eq!(before[field], after[field], "{field} after {kind}");
                }
            } else {
                assert_eq!(before, after, "{seat:?} board after {kind}");
            }
        }
        if let Some([mut public, mut omni]) = watchers {
            // Match live observer delivery. Only a full grant gains deck
            // order, after the ordinary read-only filter has run.
            for board in [&mut public, &mut omni] {
                perspective::ReadOnly::Observer.filter(board).unwrap();
            }
            perspective::reveal_decks(game, &mut omni);
            wire::compact("observer", "public", &public);
            wire::compact("observer", "omni", &omni);
        }
        *game = resumed;
        self.links = links;
        self.frames.push(Frame {
            seats: restored,
            observers,
        });
        frame
    }
    fn choose(&mut self, pick: impl Fn(&Action) -> bool) {
        let action = self.advance_to(pick);
        self.apply(action);
    }
    fn advance_to(&mut self, pick: impl Fn(&Action) -> bool) -> Action {
        for _ in 0..32 {
            let menu = self.game.menu(self.game.trusted_game().side);
            if let Some(a) = menu.iter().find(|a| pick(a)) {
                return a.clone();
            }
            assert!(menu.contains(&Action::Continue), "stalled at {menu:?}");
            self.apply(Action::Continue);
        }
        panic!("missing action")
    }
    fn step(&mut self, a: Action) {
        self.choose(|x| *x == a);
    }
    fn last(&self) -> &[Value; 2] {
        &self.frames.last().unwrap().seats
    }
    fn lines(&self, seat: &str) -> Vec<String> {
        self.frames
            .iter()
            .flat_map(|b| {
                let v = b.view(seat);
                v["log"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|l| l.as_str().unwrap().to_owned())
                    .collect::<Vec<_>>()
            })
            .collect()
    }
}

#[test]
fn clearing_counters_preserves_the_public_play_but_not_the_ice_name() {
    let mut t = Table::position(json!({
        "id":"quoted","target":{"kind":"points"},"side":"corp","clicks":3,
        "corp":{"identity":"the_syndicate_profit_over_principle","credits":20,"hand":["business_as_usual"],"deck":["hedge_fund"]},
        "runner":{"identity":"the_catalyst_convention_breaker","credits":5},
        "servers":[{"id":"rd","ice":[{"id":"sandstone","rezzed":false,"counters":{"virus":2}}]}]
    }));
    let g = t.game.trusted_game();
    let target = g.server("rd").unwrap().ice[0].uid;
    let uid = g.handle(&g.server("rd").unwrap().ice[0]);
    t.choose(|a| matches!(a, Action::Play { .. }));
    let before = t.last().clone();
    t.step(Action::CorpChoice(
        trace7_rules::corp_extra::orders::Choice::Mode(
            trace7_live::manual::cards::orders::modes::ModeId::RemoveVirus,
        ),
    ));
    if t.game.menu(Corp) == [Action::Select(target)] {
        t.apply(Action::Select(target));
    }
    for seat in ["runner", "public"] {
        let start = perspective::project(&before, seat).unwrap();
        let play = start["events"]
            .as_array()
            .unwrap()
            .iter()
            .find(|x| x["kind"] == "play")
            .unwrap();
        let v = perspective::project(t.last(), seat).unwrap();
        let e = v["events"]
            .as_array()
            .unwrap()
            .iter()
            .rfind(|x| x["kind"] == "effect")
            .unwrap_or_else(|| panic!("{} {:?}", v["events"], t.game.menu(Corp)));
        assert_eq!(
            v["boardReceipts"],
            json!([{"kind":"counter","uid":uid,"counter":"virus",
            "amount":-2,"at":v["logCount"],"event":e["eventId"],"action":play["action"]}])
        );
        assert_eq!(
            v["logMessages"].as_array().unwrap().last().unwrap()["cause"],
            json!({"kind":"card","id":"business_as_usual","uid":play["uid"],"playEvent":play["eventId"]})
        );
        assert!(
            !v["logMessages"]
                .to_string()
                .to_lowercase()
                .contains("sandstone")
        );
    }
}

#[test]
fn both_donors_pay_their_own_virus_under_the_same_invocation() {
    let mut t = Table::position(json!({
        "id":"quoted","target":{"kind":"points"},"side":"runner","active":"corp","clicks":1,
        "corp":{"identity":"the_syndicate_profit_over_principle","credits":5,"deck":["hedge_fund"]},
        "runner":{"identity":"the_catalyst_convention_breaker","credits":5,"deck":["diesel","carmen"]},
        "rig":["the_nihilist",{"id":"leech","counters":{"virus":2}},{"id":"pelangi","counters":{"virus":2}}]
    }));
    let g = t.game.trusted_game();
    let source = g.handle(&g.rig[0]);
    let mut activation = None;
    t.step(Action::Credit);
    t.step(Action::EndTurn);
    t.step(Action::Answer(true));
    for i in [1, 2] {
        let g = t.game.trusted_game();
        let uid = g.handle(&g.rig[i]);
        t.step(Action::Runner(trace7_rules::runner::Choice::Pick(
            g.rig[i].uid,
        )));
        assert_eq!(t.game.trusted_game().rig[i].virus, 1);
        for v in t.last() {
            let e = v["events"].as_array().unwrap().last().unwrap();
            let action = activation.get_or_insert_with(|| e["action"].clone());
            assert_eq!(action["uid"], source);
            assert_eq!(
                v["boardReceipts"],
                json!([{"kind":"counter","uid":uid,"counter":"virus","amount":-1,
                "at":v["logCount"],"event":e["eventId"],"action":action}])
            );
            assert_eq!(
                v["logMessages"].as_array().unwrap().last().unwrap()["cause"],
                json!({"kind":"card","id":"the_nihilist","uid":source})
            );
        }
    }
    assert_eq!(t.game.trusted_game().rig[0].virus, 0);
}

#[test]
fn each_automatic_strength_increase_owns_one_distinct_power_payment() {
    let mut t = Table::new(encounter(
        "maskirovka",
        json!([{"id":"propeller","counters":{"power":4}}]),
        10,
    ));
    let g = t.game.trusted_game();
    let uid = g.handle(&g.rig[0]);
    let a = t
        .game
        .menu(Runner)
        .iter()
        .find(|a| view::action(g, a)["dynamic"] == "auto-pump-and-break")
        .unwrap()
        .clone();
    t.apply(a);
    for v in t.last() {
        let costs = v["boardReceipts"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|r| r["kind"] == "counter" && r["uid"] == uid && r["amount"] == -1)
            .map(|r| json!({"kind":"event","event":r["event"]}))
            .collect::<Vec<_>>();
        assert_eq!(costs.len(), 2);
        assert_ne!(costs[0], costs[1]);
        let boosts = v["events"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|e| e["kind"] == "run" && e["boost"]["source"] == uid)
            .map(|e| e["cause"].clone())
            .collect::<Vec<_>>();
        assert_eq!(boosts, costs);
    }
}

#[test]
fn the_server_toll_reports_only_the_selected_cost_before_success() {
    for (answer, clicks, credits, caption) in [
        (
            RunChoice::Spend(2),
            1,
            7,
            "Runner spends 2 clicks · Manegarm Skunkworks",
        ),
        (
            RunChoice::Pay(5),
            3,
            2,
            "Runner pays 5 credits · Manegarm Skunkworks",
        ),
        (RunChoice::EndRun, 3, 7, "Manegarm Skunkworks ends the run"),
    ] {
        let mut t = Table::position(json!({
            "id":"quoted","target":{"kind":"points"},"side":"runner","clicks":4,
            "corp":{"identity":"the_syndicate_profit_over_principle","credits":5,"deck":["hedge_fund"]},
            "runner":{"identity":"the_catalyst_convention_breaker","credits":7},
            "servers":[{"id":"remote1","root":[{"id":"manegarm_skunkworks","rezzed":true}]}]
        }));
        let ends = answer == RunChoice::EndRun;
        t.step(Action::Run("remote1".into()));
        t.step(Action::Encounter(answer));
        for _ in 0..16 {
            let g = t.game.trusted_game();
            if g.run.is_none() || !t.game.menu(g.side).contains(&Action::Continue) {
                break;
            }
            t.apply(Action::Continue);
        }
        let g = t.game.trusted_game();
        assert_eq!((g.runner.clicks, g.runner.credits), (clicks, credits));
        for seat in ["runner", "corp", "public", "omni"] {
            let log = t.lines(seat);
            let start = log
                .iter()
                .position(|l| l == "Runner runs Server 1")
                .unwrap_or_else(|| panic!("{log:?}"));
            let stop = log.iter().position(|l| l.starts_with("Successful run"));
            assert_eq!(stop.is_none(), ends, "{log:?}");
            assert_eq!(log[start + 1..stop.unwrap_or(log.len())], [caption]);
        }
    }
}

#[test]
fn a_demand_spends_the_last_click_while_a_subroutine_causes_a_loss() {
    for demand in [true, false] {
        let mut t = Table::position(json!({
            "id":"quoted","target":{"kind":"points"},"side":"runner","clicks":2,
            "corp":{"identity":"the_syndicate_profit_over_principle","credits":5,"deck":["hedge_fund"]},
            "runner":{"identity":"the_catalyst_convention_breaker","credits":7},
            "servers":[{"id":"hq","ice":["m_i_c"]}]
        }));
        let uid = t.game.trusted_game().server("hq").unwrap().ice[0].uid;
        t.step(Action::Run("hq".into()));
        if demand {
            t.step(Action::Ability { uid, index: 0 });
            t.step(Action::Encounter(RunChoice::Spend(1)));
        }
        for _ in 0..30 {
            let g = t.game.trusted_game();
            if g.runner.clicks == 0 {
                break;
            }
            let opts = t.game.menu(g.side);
            let next = opts
                .iter()
                .find(|a| matches!(a, Action::Continue))
                .unwrap_or_else(|| panic!("{opts:?}"))
                .clone();
            t.apply(next);
        }
        assert_eq!(t.game.trusted_game().runner.clicks, 0);
        let lines = t
            .lines("runner")
            .into_iter()
            .filter(|line| line.starts_with("Runner spends") || line.starts_with("Runner loses"))
            .collect::<Vec<_>>();
        let verb = if demand { "spends" } else { "loses" };
        assert_eq!(lines, [format!("Runner {verb} 1 click · M.I.C.")]);
    }
}

#[test]
fn hidden_multi_click_source_is_not_reconstructed_from_the_next_public_handle() {
    use trace7_live::manual::ClickChange;
    let game = ManualMatch::from_puzzle(&json!({
        "id":"quoted","target":{"kind":"points"},"side":"corp","clicks":3,
        "corp":{"identity":"the_syndicate_profit_over_principle","credits":5,
            "hand":["kakurenbo"],"deck":["hedge_fund"]},
        "runner":{"identity":"the_catalyst_convention_breaker","credits":5}
    }))
    .unwrap();
    let mut g = game.trusted_game().clone();
    let hidden = Source::from(&g.corp.hand[0]);
    // Model a debit which precedes a card's public announcement; the
    // visibility test is against that original handle alone.
    let activity = Activity {
        clicks: vec![ClickChange {
            side: Corp,
            before: 3,
            amount: -3,
            source: Some(hidden),
        }],
        ..Default::default()
    };
    let check = |game: &ManualMatch| {
        let facts = Events::derive(game, &activity);
        let views = SIDES.map(|viewer| {
            let mut v = board::view(game, viewer);
            facts.project(game, viewer, Corp, "play", &mut v);
            v
        });
        assert!(views[Runner as usize].get("clickChanges").is_none());
        assert!(
            perspective::project(&views, "public")
                .unwrap()
                .get("clickChanges")
                .is_none()
        );
    };
    check(&game);
    let mut copy = g.corp.hand.remove(0);
    g.rotate(&mut copy);
    assert_ne!(copy.handle, hidden.handle);
    copy.faceup = true;
    g.corp.removed.push(copy);
    check(&ManualMatch::opened(g));
}

#[test]
fn both_seats_can_attribute_a_card_cost_before_or_after_target_selection() {
    for (ice, tool, payment) in [
        ("pharos", json!("boomerang"), "trashSelf"),
        (
            "whitespace",
            json!({"id":"matryoshka","hosted":["matryoshka"]}),
            "flipHostedCopy",
        ),
    ] {
        for shortcut in [true, false] {
            let mut t = Table::new(encounter(ice, json!([tool]), 20));
            let g = t.game.trusted_game();
            let action = t
                .game
                .menu(Runner)
                .iter()
                .find(|a| g.action_terms(a).breaks.is_some_and(|q| q.accepts(&[0, 1])))
                .unwrap()
                .clone();
            let r = g.run.as_ref().unwrap();
            let target = g.uid(r.ice.unwrap());
            let handles = [0, 1].map(|i| g.row_handle(r.row_id(i).unwrap()));
            t.submit(
                action,
                binding(&t.game),
                shortcut.then_some((&target, &handles)),
            );
            let keys = t.last().each_ref().map(|v| {
                let events = v["events"].as_array().unwrap();
                let paid: Vec<_> = events
                    .iter()
                    .filter(|e| e["cardPayment"]["kind"] == payment)
                    .collect();
                assert_eq!(paid.len(), 1, "{events:?}");
                paid[0]["action"]["key"].as_str().unwrap().to_string()
            });
            if !shortcut {
                // The exact two-row payment automatically includes the only
                // remaining eligible row. The up-to-two payment still asks.
                let choices = if payment == "trashSelf" { 2 } else { 1 };
                for index in 0..choices {
                    t.apply(Action::Encounter(RunChoice::Sub(index)));
                    assert!(t.last().iter().all(|v| !v["events"].as_array().is_some_and(
                        |events| events.iter().any(|e| e.get("cardPayment").is_some())
                    )));
                }
            }
            let run = t.game.trusted_game().run.as_ref().unwrap();
            assert!(run.subs[0].broken && run.subs[1].broken);
            for (seat, v) in t.last().iter().enumerate() {
                let events = v["events"].as_array().unwrap();
                let result = events
                    .iter()
                    .find(|e| !e["break"].is_null())
                    .unwrap_or_else(|| {
                        panic!("missing break for {payment} shortcut {shortcut}: {events:?}")
                    });
                assert_eq!(result["action"]["key"], keys[seat]);
            }
        }
    }
}

#[test]
fn the_hosted_virus_pays_once_before_pausing_to_select_a_subroutine() {
    let game = ManualMatch::from_puzzle(&json!({
        "id":"quoted","target":{"kind":"points"},"side":"runner","clicks":4,
        "corp":{"identity":"the_syndicate_profit_over_principle","credits":5,"deck":["hedge_fund"]},
        "runner":{"identity":"the_catalyst_convention_breaker","credits":5},
        "servers":[{"id":"rd","ice":["tithe"]}],"rig":[{"id":"botulus","counters":{"virus":1}}]
    }))
    .unwrap();
    let mut g = game.trusted_game().clone();
    g.rig[0].host = Some(g.server("rd").unwrap().ice[0].uid);
    let card = &g.rig[0];
    let uid = card.uid;
    let handle = g.handle(card);
    let mut t = Table::new(ManualMatch::opened(g));
    t.step(Action::Run("rd".into()));
    t.step(Action::Ability { uid, index: 0 });
    let v = &t.last()[Runner as usize];
    let e = v["events"].as_array().unwrap().last().unwrap();
    assert_eq!(
        v["boardReceipts"],
        json!([{"kind":"counter","uid":handle,"counter":"virus","amount":-1,"at":v["logCount"], "event":e["eventId"],"action":e["action"]}])
    );
    t.step(Action::Encounter(RunChoice::Sub(0)));
    let v = &t.last()[Runner as usize];
    assert!(
        !v["boardReceipts"]
            .as_array()
            .is_some_and(|rows| rows.iter().any(|r| r["kind"] == "counter"))
    );
    assert!(
        v["events"]
            .as_array()
            .unwrap()
            .iter()
            .any(|e| e["kind"] == "run" && e["break"]["source"]["uid"] == handle)
    );
    assert_eq!(t.game.trusted_game().rig[0].virus, 0);
}

#[test]
fn only_the_runner_removing_the_tag_collects_the_reward() {
    let mut t = Table::position(json!({
        "id":"quoted","target":{"kind":"points"},"side":"runner","clicks":4,
        "corp":{"identity":"the_syndicate_profit_over_principle","credits":8,"deck":["hedge_fund"]},
        "runner":{"identity":"the_catalyst_convention_breaker","credits":5},
        "servers":[{"id":"remote1","root":[{"id":"b_1001","rezzed":true}]},{"id":"rd","ice":[{"id":"ping","rezzed":false}]}],"rig":["valentina_ferreira_carvalho"]
    }));
    let uid = t.game.trusted_game().server("remote1").unwrap().root[0].uid;
    t.step(Action::Run("rd".into()));
    t.choose(|a| matches!(a, Action::Rez { .. }));
    t.step(Action::Ability { uid, index: 0 });
    let g = t.game.trusted_game();
    assert_eq!((g.runner.tags, g.runner.credits), (0, 5));
    for s in ["corp", "runner"] {
        let lines = t.lines(s);
        assert_eq!(
            &lines[lines.len() - 3..],
            [
                "Runner takes 1 tag · Ping",
                "Corp uses B-1001 · removes 1 tag to end the run",
                "B-1001 ends the run"
            ]
        );
    }
}

#[test]
fn the_runner_can_remove_a_tag_on_the_corp_turn_and_get_paid() {
    let mut t = Table::position(json!({
        "id":"quoted","target":{"kind":"points"},"side":"corp","clicks":3,
        "corp":{"identity":"the_syndicate_profit_over_principle","credits":8,"deck":["hedge_fund"]},
        "runner":{"identity":"the_catalyst_convention_breaker","credits":5,"tags":1},
        "rig":["valentina_ferreira_carvalho","no_free_lunch"]
    }));
    let g = t.game.trusted_game();
    assert_eq!(g.active, Corp);
    t.step(Action::Ability {
        uid: g.rig[1].uid,
        index: 1,
    });
    let g = t.game.trusted_game();
    assert_eq!((g.runner.tags, g.runner.credits), (0, 6));
    let log = t.lines("corp");
    assert!(
        log.iter()
            .any(|l| l == "Runner uses No Free Lunch · removes 1 tag"),
        "{log:?}"
    );
}

#[test]
fn the_corp_recovers_a_stolen_agenda_using_a_tag() {
    let mut t = Table::position(json!({
        "id":"quoted","target":{"kind":"points"},"side":"corp","clicks":3,
        "corp":{"identity":"the_syndicate_profit_over_principle","credits":8,"deck":["hedge_fund"]},
        "runner":{"identity":"the_catalyst_convention_breaker","credits":5,"tags":1,"scored":["oracle_thinktank"]}
    }));
    let uid = t.game.trusted_game().runner.scored[0].uid;
    t.step(Action::Ability { uid, index: 0 });
    let g = t.game.trusted_game();
    assert!(g.corp.deck.iter().any(|p| p.uid == uid));
    assert_eq!(g.runner.tags, 0);
    let log = t.lines("runner");
    assert!(
        log.iter()
            .any(|l| l == "Corp uses Oracle Thinktank · removes 1 tag"),
        "{log:?}"
    );
}

#[test]
fn liability_is_paid_before_the_identity_reacts_or_the_ice_is_revealed() {
    for ice in ["valentao", "piranhas"] {
        for tag in [false, true] {
            let identity = if tag {
                "synapse_global_faster_than_thought"
            } else {
                "editorial_division_ad_nihilum"
            };
            let mut t = Table::position(json!({
                "id":"quoted","target":{"kind":"points"},"side":"runner","clicks":4,
                "corp":{"identity":identity,"credits":5,"hand":["offworld_office"],"deck":["hedge_fund"]},
                "runner":{"identity":"the_catalyst_convention_breaker","credits":5,"tags":u8::from(tag)},
                "servers":[{"id":"rd","ice":[{"id":ice,"rezzed":false}]}]
            }));
            t.step(Action::Run("rd".into()));
            t.choose(|a| matches!(a, Action::Rez { .. }));
            if tag {
                t.apply(Action::Answer(false));
            }
            let g = t.game.trusted_game();
            let card = &g.server("rd").unwrap().ice[0];
            let title = &card.id.card().title;
            assert!(!card.rezzed);
            assert_eq!(
                g.prompt.as_ref().map(|p| p.source),
                Some(g.corp.identity.uid),
                "{identity} {:?}",
                t.game.menu(Corp)
            );
            assert_eq!(
                (g.corp.credits, g.runner.tags, g.bad_pub),
                (0, 0, u8::from(!tag))
            );
            let lines = t.lines("runner");
            assert!(lines.iter().all(|s| !s.contains(title)), "{lines:?}");
            if tag {
                assert!(
                    lines.iter().any(|s| s == "Corp removes 1 tag to rez ice"),
                    "{lines:?}"
                );
                let [corp, runner] = t.last();
                assert_eq!(corp["focus"]["id"], identity);
                let [public, omni] = t.frames.last().unwrap().observers.as_ref().unwrap();
                for (v, known) in [(corp, true), (omni, true), (runner, false), (public, false)] {
                    let reason = if known {
                        json!({"kind":"card","id":ice})
                    } else {
                        json!({"kind":"hidden"})
                    };
                    assert_eq!(
                        v["logMessages"].as_array().unwrap().last().unwrap()["cause"],
                        reason
                    );
                    let [credits, tags] = v["resources"].as_array().unwrap().as_slice() else {
                        panic!("Wrong number of payments")
                    };
                    assert_eq!(credits["owner"], "payment");
                    assert_eq!(credits["cause"], reason);
                    assert_eq!(credits["side"], "corp");
                    assert_eq!(credits["reason"], "paid");
                    assert_eq!(credits["kind"], "credits");
                    assert_eq!(credits["amount"], -5);
                    let event = v["events"].as_array().unwrap().last().unwrap();
                    assert_eq!(tags["owner"], event["at"]);
                    assert_eq!(tags["owner"], v["logCount"]);
                    assert_eq!(
                        tags["cause"],
                        json!({"kind":"event","event":event["eventId"]})
                    );
                    assert_eq!(tags["side"], "runner");
                    assert_eq!(tags["kind"], "tags");
                    assert_eq!(tags["amount"], -1);
                    for item in [credits, tags] {
                        assert!(item.get("sourceUid").is_none() && item.get("action").is_none());
                        if known {
                            assert_eq!(item["sourceId"], ice);
                            assert_eq!(item["sourceMessage"], view::printed_title(card.id));
                        } else {
                            assert!(item.get("sourceId").is_none());
                            assert_eq!(item["sourceMessage"], json!({"key":"Rez"}));
                        }
                    }
                }
            }
            t.apply(Action::Answer(false));
            let g = t.game.trusted_game();
            assert!(g.server("rd").unwrap().ice[0].rezzed);
            assert_eq!((g.corp.credits, g.bad_pub), (0, u8::from(!tag)));
            if tag {
                let previous = &t.frames[t.frames.len() - 2].seats[Runner as usize];
                assert_eq!(
                    previous["logMessages"].as_array().unwrap().last().unwrap()["cause"]["kind"],
                    "hidden"
                );
                let log = t.lines("runner");
                assert!(
                    log.contains(&format!("Corp rezzes {title} for 5 credits")),
                    "{log:?}"
                );
            }
        }
    }
}
mod toll;
