//! Exercise the production engine and a passive observer in lockstep.
//! Nothing from inspectable engine state is passed to the policy.
use super::*;
use crate::milestones::Milestones;
use serde_json::{Value, json};
use trace7_live::manual::{ManualMatch, view};
use trace7_rules::observation::{AccessKind, PickPurpose};
use trace7_rules::{
    Phase,
    Side::{Corp, Runner},
    id,
};

pub(crate) struct Pair {
    pub game: Game,
    baseline: Game,
    pub labels: Milestones,
    pub audit: RunAudit,
    prompts: [usize; 2],
}

pub(crate) fn pair(side: Side, clicks: u8, servers: Value, hand: Value, deck: Value) -> Pair {
    let setup = json!({
        "id":"run-audit","side":side.name(),"active":side.name(),"target":{"kind":"points"},
        "clicks":clicks,"servers":servers,"rig":[],
        "corp":{"identity":"the_syndicate_profit_over_principle","credits":0,
            "deck":deck,"discard":["hedge_fund","sprint"]},
        "runner":{"identity":"the_catalyst_convention_breaker","credits":6,
            "hand":hand,"deck":["diesel","sure_gamble"]}
    });
    let mut game = ManualMatch::from_puzzle(&setup)
        .unwrap()
        .trusted_game()
        .clone();
    game.objective = None;
    let mut pair = Pair {
        baseline: game.clone(),
        game,
        labels: Milestones::default(),
        audit: RunAudit::default(),
        prompts: [0, 0],
    };
    pair.combine();
    pair
}

impl Pair {
    pub fn both(&mut self, mut action: impl FnMut(&mut Game)) {
        action(&mut self.game);
        action(&mut self.baseline);
    }

    fn combine(&mut self) {
        self.both(|game| {
            if game.can_combine() {
                game.combine().unwrap()
            }
        })
    }

    fn assert_same(&self) {
        assert_eq!(self.game.random_index, self.baseline.random_index);
        assert_eq!(self.game.reason, self.baseline.reason);
        assert_eq!(self.game.winner, self.baseline.winner);
        for seat in [Corp, Runner] {
            let seat_view = |g: &Game| {
                let mut actions = vec![];
                if g.side == seat && !g.is_finished() {
                    actions = g.actions();
                }
                view::view(g, seat, &actions)
            };
            assert_eq!(seat_view(&self.game), seat_view(&self.baseline));
        }
    }

    pub fn step(&mut self, select: impl Fn(&Offer) -> bool) -> usize {
        self.assert_same();
        assert!(self.labels.outcomes(&self.game).is_none());
        let menu = self.game.actions();
        assert_eq!(menu, self.baseline.actions());
        let seat = self.game.side;
        let v = self.game.observe(seat, &menu).unwrap();
        let i = v
            .offers
            .iter()
            .position(select)
            .unwrap_or_else(|| panic!("{seat:?} {} {menu:?}", v.phase));
        let action = menu[i].clone();
        self.labels.selected(&self.game, &action, menu.len() > 1);
        self.audit.selected(&v, &v.offers[i]);
        // Both matches have the ordinary engine journal (including cascades
        // and result causes). Only the audited one feeds sampling observers.
        self.both(Game::begin_recording);
        self.game.apply(action.clone()).unwrap();
        self.baseline.apply(action).unwrap();
        self.labels.resolved(&self.game);
        self.audit.resolved(&self.game);
        self.combine();
        self.assert_same();
        let p = &mut self.prompts[usize::from(seat == Runner)];
        let current = *p;
        *p += 1;
        current
    }

    pub fn settle(&mut self) {
        for _ in 0..48 {
            if self.game.is_finished()
                || self.game.phase == Phase::Action && self.game.run.is_none()
            {
                return;
            }
            self.step(|a| {
                a.kind == "continue"
                    || matches!(a.access, Some(AccessKind::Steal | AccessKind::Leave))
                    || a.pick_purpose == Some(PickPurpose::Access)
            });
        }
        panic!("unfinished run: {:?}", self.game.actions())
    }

    pub fn run(&mut self, server: &str) -> usize {
        let i = self.step(|a| a.kind == "run" && a.server.as_deref() == Some(server));
        self.settle();
        i
    }

    fn event(&mut self, source: &str, server: &str) {
        self.step(|a| a.kind == "play" && a.id == Some(id(source).unwrap()));
        self.step(|a| a.server.as_deref() == Some(server) || a.mode.as_deref() == Some(server));
        self.settle();
    }

    fn runs(&self) -> &[Attempt] {
        &self.audit.summary().runs
    }
}

fn setup(servers: Value) -> Pair {
    pair(
        Runner,
        4,
        servers,
        json!(["overclock", "sure_gamble"]),
        json!(["hedge_fund", "sprint"]),
    )
}

fn before(r: &Attempt) -> &Commitment {
    &r.before.as_ref().unwrap().commitment
}

// neuralRunAudit:49
#[test]
fn the_following_corp_turn_uses_actual_score_events_even_with_no_captions() {
    let mut p = pair(
        Runner,
        1,
        json!([{"id":"remote1","root":[{"id":"offworld_office","counters":{"advancement":4}}]}]),
        json!([]),
        json!(["hedge_fund", "sprint"]),
    );
    for kind in [
        "credit", "end-turn", "score", "credit", "credit", "credit", "end-turn",
    ] {
        p.step(|a| a.kind == kind);
        p.settle();
    }
    assert_eq!(
        p.audit.summary().opportunities[0].next_corp,
        Some(FollowingTurn {
            scores: 1,
            points: 2,
            servers: vec![Some("remote1".to_owned())],
            complete: true,
        })
    );
}

// neuralRunAudit:68
#[test]
fn a_silent_shuffle_forgets_the_retained_rd_top_even_with_identical_copies() {
    let mut p = pair(
        Runner,
        4,
        json!([]),
        json!([]),
        json!(["hedge_fund", "hedge_fund"]),
    );
    p.run("rd");
    p.run("rd");
    p.both(|g| g.shuffle(Corp));
    p.run("rd");
    let [first, repeat, shuffled] = p.runs() else {
        panic!("{:?}", p.runs())
    };
    assert_eq!(
        [first, repeat, shuffled].map(|r| before(r).rd_succeeded),
        [false, true, true]
    );
    assert_eq!(
        [first, repeat, shuffled].map(|r| before(r).rd_known_top),
        [None, Some(id("hedge_fund").unwrap()), None]
    );
    assert_eq!(
        [first, repeat, shuffled].map(|r| before(r).rd_retained),
        [false, true, false]
    );
    assert_eq!(
        [first, repeat, shuffled].map(|r| r.rd.known_top_read),
        [false, true, false]
    );
    assert_eq!(
        [first, repeat, shuffled].map(|r| r.rd.retained_top_read),
        [false, true, false]
    );
    assert!(before(first).choice.id.is_none());
}

#[test]
fn an_awakening_center_child_is_never_an_extra_read_of_the_deck() {
    let mut p = pair(
        Runner,
        4,
        json!([{"id":"rd","root":[{"id":"awakening_center","rezzed":true,"hosted":["eli_1_0"]}]}]),
        json!([]),
        json!(["hedge_fund", "sprint"]),
    );
    p.run("rd");
    p.run("rd");
    let [first, repeat] = p.runs() else { panic!() };
    for run in [first, repeat] {
        assert_eq!(run.accesses, 3);
        assert_eq!(
            (run.rd.root, run.rd.top, run.rd.further, run.rd.uncertain),
            (2, 1, 0, 0)
        );
        assert_eq!(run.rd.first_print, Some(id("hedge_fund").unwrap()));
    }
    assert_eq!(before(repeat).rd_known_top, Some(id("hedge_fund").unwrap()));
}

// neuralRunAudit:85
#[test]
fn rd_root_upgrade_and_identical_top_have_distinct_access_origins() {
    let mut p = pair(
        Runner,
        4,
        json!([{"id":"rd","root":["manegarm_skunkworks"]}]),
        json!(["jailbreak"]),
        json!(["manegarm_skunkworks", "offworld_office"]),
    );
    p.event("jailbreak", "rd");
    p.run("rd");
    let [first, repeat] = p.runs() else { panic!() };
    assert_eq!((first.accesses, first.steals), (3, 1));
    assert_eq!(
        first.rd,
        Reads {
            top: 1,
            further: 1,
            root: 1,
            first_print: Some(id("manegarm_skunkworks").unwrap()),
            ..Reads::default()
        }
    );
    assert_eq!(
        before(repeat).rd_known_top,
        Some(id("manegarm_skunkworks").unwrap())
    );
    assert!(repeat.rd.retained_top_read);
    assert_eq!((repeat.rd.root, repeat.rd.further), (1, 0));
}

// neuralRunAudit:106
#[test]
fn identical_stolen_copies_never_convey_future_knowledge() {
    let mut p = pair(
        Runner,
        4,
        json!([]),
        json!([]),
        json!(["offworld_office", "offworld_office"]),
    );
    p.run("rd");
    p.run("rd");
    let [first, repeat] = p.runs() else { panic!() };
    assert_eq!(first.steals, 1);
    assert_eq!(before(repeat).rd_known_top, None);
    assert!(!before(repeat).rd_retained);
    assert_eq!(repeat.rd.first_print, first.rd.first_print);
    assert!(!repeat.rd.known_top_read);
}

// neuralRunAudit:120
#[test]
fn a_second_read_left_after_a_steal_can_be_the_next_known_top() {
    let mut p = pair(
        Runner,
        4,
        json!([]),
        json!(["jailbreak"]),
        json!(["offworld_office", "hedge_fund"]),
    );
    p.event("jailbreak", "rd");
    p.run("rd");
    let [first, repeat] = p.runs() else { panic!() };
    assert_eq!(first.rd.first_print, Some(id("offworld_office").unwrap()));
    assert_eq!(first.rd.further, 1);
    assert_eq!(before(repeat).rd_known_top, Some(id("hedge_fund").unwrap()));
    assert!(repeat.rd.retained_top_read);
}

// neuralRunAudit:134
#[test]
fn failed_runs_track_distinct_attempts_but_never_hidden_targets() {
    let mut p = setup(
        json!([{"id":"remote1","ice":["palisade"],"root":[{"id":"urtica_cipher","counters":{"advancement":2}}]}]),
    );
    p.run("remote1");
    p.run("remote1");
    assert_eq!(p.audit.summary().runner_turns, 1);
    let [first, second] = p.runs() else { panic!() };
    assert_ne!(first.event, second.event);
    assert_eq!((before(first).clicks, before(second).clicks), (4, 3));
    for attempt in p.runs() {
        assert_eq!(attempt.kind, Initiator::Basic);
        assert_eq!(attempt.outcome, Outcome::Stopped(RunStop::Ice));
        assert!(!attempt.success);
        assert_eq!(attempt.accesses, 0);
        let site = &attempt.before.as_ref().unwrap().target;
        assert_eq!(site.advancement, 2);
        assert_eq!(site.rezzed[0].id, id("palisade").unwrap());
        assert!(before(attempt).choice.id.is_none());
        assert!(attempt.source.is_none() && attempt.rd.first_print.is_none());
    }
    let site = &p.audit.summary().opportunities[0].sites[0];
    assert_eq!((site.attempts, site.accesses, site.steals), (2, 0, 0));
    // Even the complete post-run summary must be indistinguishable
    // when an inaccessible trap is replaced by an advanced agenda.
    let mut alternate = setup(json!([{
        "id":"remote1","ice":["palisade"],
        "root":[{"id":"offworld_office","counters":{"advancement":2}}]
    }]));
    alternate.run("remote1");
    alternate.run("remote1");
    assert_eq!(p.audit.summary(), alternate.audit.summary());
}

// neuralRunAudit:156
#[test]
fn run_event_freezes_the_original_click_credits_and_grip_before_payment() {
    let mut p = setup(json!([{"id":"remote1","root":["offworld_office"]}]));
    p.event("overclock", "remote1");
    let [r] = p.runs() else { panic!() };
    assert_eq!(r.kind, Initiator::Event);
    assert_eq!(r.source, Some(id("overclock").unwrap()));
    let before = before(r);
    assert_eq!((before.credits, before.clicks, before.grip), (6, 4, 2));
    assert!(r.success);
    assert_eq!(
        (r.accesses, r.steals, r.stolen_points, r.point_gain),
        (1, 1, 2, 2)
    );
    assert_eq!(before.choice.id, Some(id("overclock").unwrap()));
    assert!(before.rd_known_top.is_none());
}

#[test]
fn a_steal_can_cross_the_255_tag_boundary_during_a_run() {
    let mut p = setup(json!([{"id":"remote1","root":["tomorrows_headline"]}]));
    p.both(|game| game.runner.tags = 255);
    p.run("remote1");
    let [run] = p.runs() else { panic!() };
    assert_eq!(run.steals, 1);
    assert_eq!(before(run).tags, 255);
    assert_eq!(run.after.as_ref().unwrap().tags, 256);
    assert_eq!(p.game.runner.tags, 256);
}

// neuralRunAudit:174
#[test]
fn automatically_resolved_archives_cards_count_as_accesses() {
    let mut p = setup(json!([]));
    p.run("archives");
    let [r] = p.runs() else { panic!() };
    assert_eq!((r.accesses, r.steals, r.success), (2, 0, true));
}

// neuralRunAudit:184
#[test]
fn success_and_lethal_access_are_independent_outcomes() {
    let mut p = pair(
        Runner,
        4,
        json!([{"id":"remote1","root":["urtica_cipher"]}]),
        json!(["sure_gamble"]),
        json!(["ice_wall", "hedge_fund"]),
    );
    p.run("remote1");
    let [r] = p.runs() else { panic!() };
    assert_eq!(p.game.reason.as_deref(), Some("flatline"));
    assert!(r.success && r.flatline);
    assert_eq!((r.accesses, r.steals), (1, 0));
    assert!(before(r).choice.id.is_none());
    assert!(before(r).rd_known_top.is_none());
}

mod opportunities;
