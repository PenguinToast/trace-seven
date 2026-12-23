//! Historical Runner card suites. Reuse the rules-level fixture for play,
//! priority, restrictions, payment prompts and physical-copy assertions.
use super::{resources::site, vantage::top, *};
use crate::pay;

fn game(identity: &str) -> Game {
    let mut g = table();
    g.serial = 7;
    g.runner.identity.id = id(identity).unwrap();
    while g.corp.deck.len() < 10 {
        let p = g.create_copy(id("hedge_fund").unwrap()).unwrap();
        g.corp.deck.push(p);
    }
    g
}

fn ready(g: &mut Game) {
    while g.phase == Phase::Response {
        g.apply(Continue).unwrap();
    }
    g.combined = true;
}

fn legal_play(g: &Game, uid: Uid) -> Option<Action> {
    g.actions()
        .into_iter()
        .find(|a| matches!(a,Action::Play{uid:id,..} if *id==uid))
}

fn use_event(g: &mut Game, uid: Uid) {
    ready(g);
    let play = legal_play(g, uid).unwrap_or_else(|| {
        panic!(
            "cannot play {} in {:?}",
            piece(g, uid).id.name(),
            g.actions()
        )
    });
    g.apply(play).unwrap();
}

fn skip(m: &[Action]) -> Option<Action> {
    prefer(m, Answer(false)).or_else(|| prefer(m, Action::Runner(runner::Choice::Pass)))
}

fn amount(g: &Game, m: &[Action], n: i16) -> Option<Action> {
    prefer(m, Action::Runner(runner::Choice::Amount(n)))
        .or_else(|| m.iter().find(|a| view::action(g, a)["mode"] == n).cloned())
}

fn targets(g: &Game, m: &[Action], uids: &[Uid]) -> Option<Action> {
    prefer(m, Action::Runner(runner::Choice::Keep))
        .or_else(|| uids.iter().find_map(|uid| target(g, m, *uid)))
}

mod creation;
fn setup() -> Game {
    game("iain_stirling_retired_spook")
}
fn yes(m: &[Action]) -> Option<Action> {
    prefer(m, Answer(true)).or_else(|| prefer(m, Encounter(Choice::Steal)))
}
fn named(m: &[Action], print: &str) -> Option<Action> {
    prefer(m, Action::Name(id(print).unwrap()))
}
fn started(g: &mut Game) {
    runner::start(g).unwrap();
    g.settle().unwrap();
}
fn central(m: &[Action], server: &str) -> Option<Action> {
    site(m, server).or_else(|| {
        prefer(
            m,
            Action::Runner(runner::Choice::Assign(Some(server.to_owned()))),
        )
    })
}
fn fully(m: &[Action], breaker: Uid) -> Option<Action> {
    m.iter()
        .find(|a| matches!(a,Encounter(Choice::FullBreak{uid,..}) if *uid==breaker))
        .cloned()
        .or_else(|| breaking(m, breaker))
}

mod destiny;
fn score(g: &mut Game, p: Uid) {
    g.active = Corp;
    g.side = Corp;
    g.piece_mut(p).unwrap().advancement = g.requirement(piece(g, p));
    g.corp_apply(Action::Score(p)).unwrap();
}
fn back_to_runner(g: &mut Game) {
    g.active = Runner;
    g.side = Runner;
    g.phase = Phase::Action;
}
fn event_cost(g: &Game, p: Uid) -> i16 {
    match legal_play(g, p).unwrap() {
        Action::Play { cost, .. } => cost,
        _ => unreachable!(),
    }
}

mod honor;

fn fresh(identity: &str) -> Game {
    let deck = |name, card| crate::Deck {
        identity: id(name).unwrap(),
        format: "starter".into(),
        copies: vec![id(card).unwrap(); 16],
    };
    Game::new(
        "rig-rulings",
        [
            deck("the_syndicate_profit_over_principle", "hedge_fund"),
            deck(identity, "sure_gamble"),
        ],
    )
    .unwrap()
}
fn opening(identity: &str) -> Game {
    let mut g = fresh(identity);
    g.apply(Action::Keep).unwrap();
    g
}

mod order;

fn stolen(g: &mut Game, print: &str) -> Uid {
    let p = g.create_copy(id(print).unwrap()).unwrap();
    let uid = p.uid;
    g.add_to_score_area(p, Runner, false).unwrap();
    uid
}
fn stack<const N: usize>(g: &mut Game, names: [&str; N]) -> [Uid; N] {
    std::array::from_fn(|i| {
        let p = &mut g.runner.deck[i];
        p.id = id(names[i]).unwrap();
        p.uid
    })
}
fn install(g: &mut Game, p: Uid) {
    ready(g);
    let a = g
        .actions()
        .into_iter()
        .find(|a| matches!(a,Action::Install{uid,..} if *uid==p))
        .unwrap_or_else(|| {
            panic!(
                "cannot install {} among {:?}",
                piece(g, p).id.name(),
                g.actions()
            )
        });
    g.apply(a).unwrap();
}

mod flashpoint;
mod lunar;
mod sansan;
mod spin;
mod terminal;
