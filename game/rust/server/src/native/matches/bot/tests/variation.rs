//! A private sample belongs to a click or contest. Priority, transcript
//! boundaries and renewed transport signatures cannot resample that turn.
use super::{
    ManualMatch,
    Role::{self, Corp, Runner},
    fixed_game,
};
use crate::native::{
    KEY,
    matches::{Match, Timing, board::SignedMenu, test_seats},
};
use serde_json::json;
use trace7_ai::{Context, Memory};
use trace7_live::manual::{Action, Phase};

fn record(seed: &str) -> Match {
    KEY.get_or_init(|| [42; 32]);
    serde_json::from_value(json!({
        "id":"sample","title":"Test","seed":seed,"at":10,
        "revision":5,"branch":0,"head":5,"score":{},"seats":test_seats()
    }))
    .unwrap()
}

fn apply(game: &mut ManualMatch, timing: &mut Timing, a: Action) {
    let seat = game.trusted_game().side;
    let index = game
        .menu(seat)
        .iter()
        .position(|x| *x == a)
        .unwrap_or_else(|| panic!("{a:?} missing in {:?}", game.menu(seat)));
    game.apply(seat, game.revision(), index).unwrap();
    timing.settle(game).unwrap();
}

fn opening() -> (Match, ManualMatch, Timing) {
    let m = record("offers2");
    let mut game = fixed_game(&m.seed, "starter");
    let mut timing = Timing::smart();
    timing.configure(&mut game);
    for _ in 0..2 {
        apply(&mut game, &mut timing, Action::Keep);
    }
    assert!(game.trusted_game().combined());
    (m, game, timing)
}

fn sample(
    m: &Match,
    game: &ManualMatch,
    side: Role,
    override_roll: Option<f64>,
) -> (f64, Action, String) {
    let mut v = game.observation(side).unwrap();
    let menu = SignedMenu::new(m, game, side);
    let mut indices = Vec::new();
    let mut index = 0;
    v.offers.retain(|a| {
        let keep = side == Corp
            || a.kind == "run" && a.server.as_ref().is_some_and(|s| s.starts_with("remote"));
        if keep {
            indices.push(index);
        }
        index += 1;
        keep
    });
    if side == Runner {
        assert_eq!(indices.len(), 2);
    }
    let roll = super::super::sample(&m.seed, &v, game.trusted_game().decision_number()).unwrap();
    let choice = trace7_ai::decide(
        &v,
        &Memory::default(),
        Context {
            practice: true,
            level: 2,
            roll: Some(override_roll.unwrap_or(roll)),
            ..Default::default()
        },
    )
    .unwrap();
    let picked = indices[choice.index];
    let key = menu.key(picked);
    assert_eq!(menu.authorize(&key), Ok(picked));
    (roll, game.menu(side)[picked].clone(), key)
}

#[test]
fn rotating_signed_offers_and_clearing_the_private_draw_keep_the_same_run() {
    let mut m = record("rig-rulings");
    let mut game = ManualMatch::from_puzzle(&json!({
        "id":"sample","side":"runner","target":{"kind":"points"},"clicks":4,
        "corp":{"identity":"the_syndicate_profit_over_principle","credits":30,"deck":vec!["hedge_fund";8]},
        "runner":{"identity":"the_catalyst_convention_breaker","credits":30,"deck":vec!["sure_gamble";8],"hand":vec!["sure_gamble";4]},
        "servers":[{"id":"remote1","root":["offworld_office"]},{"id":"remote2","root":["spin_doctor"]}]
    })).unwrap();
    let mut timing = Timing::smart();
    timing.configure(&mut game);
    timing.settle(&mut game).unwrap();
    game.begin_revision(5);
    apply(&mut game, &mut timing, Action::Draw);
    let n = game.trusted_game().activity().events.len();
    let (roll, pick, key) = sample(&m, &game, Runner, None);
    // Only the journal retains the draw including its private handle. A
    // subsequent revision starts with no presentation or event history.
    game.begin_revision(6);
    m.head += 1;
    let (next, action, new_key) = sample(&m, &game, Runner, None);
    assert_ne!(key, new_key);
    assert_ne!(n, game.trusted_game().activity().events.len());
    assert_eq!(roll, next);
    assert_eq!(pick, action);
}

#[test]
fn intervening_controls_cannot_reroll_the_corp_or_reauthorize_a_stale_key() {
    let (m, mut game, mut timing) = opening();
    let target = |roll| match sample(&m, &game, Corp, Some(roll)).1 {
        Action::Install { server, .. } => server,
        a => panic!("expected an ice installation, got {a:?}"),
    };
    assert_ne!(target(0.), target(0.99));
    let (first_roll, first, _) = sample(&m, &game, Corp, None);
    apply(&mut game, &mut timing, first.clone());
    let (second_roll, second, _) = sample(&m, &game, Corp, None);
    assert_ne!(first_roll, second_roll);
    for (actor, key) in [
        (Corp, "windows"),
        (Runner, "hold"),
        (Runner, "stop/response/always"),
    ] {
        let (mut m, mut game, mut timing) = opening();
        let stale = sample(&m, &game, Corp, None).2;
        timing.update(actor, key).unwrap();
        timing.reconfigure(&mut game, actor, key).unwrap();
        m.head += 1;
        assert_eq!(game.trusted_game().phase, Phase::Response, "{key}");
        assert_eq!(game.trusted_game().side, actor);
        apply(&mut game, &mut timing, Action::Continue);
        let (roll, pick, _) = sample(&m, &game, Corp, None);
        assert_eq!((roll, &pick), (first_roll, &first));
        assert!(SignedMenu::new(&m, &game, Corp).authorize(&stale).is_err());
        apply(&mut game, &mut timing, pick);
        if key != "hold" {
            apply(&mut game, &mut timing, Action::Continue);
        }
        let (roll, pick, _) = sample(&m, &game, Corp, None);
        assert_eq!((roll, &pick), (second_roll, &second));
    }
}
