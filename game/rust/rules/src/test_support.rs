use crate::{Deck, Game, Kind, Phase, Side::Runner, Uid, id};

mod board;
mod legacy_flags;
mod rig;

const SEED: &str = "production-rules";
pub(crate) fn table() -> Game {
    let deck = |identity, print| Deck {
        identity: id(identity).unwrap(),
        format: "starter".into(),
        copies: vec![id(print).unwrap(); 12],
    };
    let mut g = Game::new(
        SEED,
        [
            deck("the_syndicate_profit_over_principle", "hedge_fund"),
            deck("the_catalyst_convention_breaker", "sure_gamble"),
        ],
    )
    .unwrap();
    g.side = Runner;
    g.active = Runner;
    g.phase = Phase::Action;
    g.runner.clicks = 4;
    g.runner.credits = 12;
    g.turn = 1;
    g.serial = 2;
    g.manual_windows = [true; 2];
    g
}

pub(crate) fn restore(g: &Game) -> Game {
    let mut next: Game = serde_json::from_slice(&serde_json::to_vec(g).unwrap()).unwrap();
    next.bind(SEED, [&g.formats[0], &g.formats[1]]).unwrap();
    assert_eq!(next.actions(), g.actions());
    next
}

/// Put a card in a pre-existing installation without giving the Corp
/// priority during a Runner fixture or firing install reactions.
pub(crate) fn hosted_ice(g: &mut Game, center: Uid, name: &str, rezzed: bool) -> Uid {
    let site = g.installed_site(center).unwrap().id.clone();
    let mut card = g.corp.deck.pop().unwrap();
    let uid = card.uid;
    card.id = id(name).unwrap();
    card.host = Some(center);
    card.rezzed = rezzed;
    g.server_mut(&site).unwrap().root.push(card);
    uid
}

pub(crate) fn install(g: &mut Game, print: &str) -> Uid {
    let p = id(print).unwrap();
    let mut piece = g.player_mut(p.card().side).deck.pop().unwrap();
    piece.id = p;
    let uid = piece.uid;
    if p.card().side == Runner {
        piece.faceup = true;
        g.rig.push(piece);
    } else {
        piece.rezzed = true;
        let hq = g.server_mut("hq").unwrap();
        if p.card().kind == Kind::Ice {
            hq.ice.push(piece);
        } else {
            hq.root.push(piece);
        }
    }
    uid
}
