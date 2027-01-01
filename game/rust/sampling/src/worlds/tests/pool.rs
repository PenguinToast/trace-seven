use super::*;
use trace7_rules::puzzle::analysis::{Piles, Position as Start};

fn action_window(identity: &str, format: &str) -> (Game, [List; 2]) {
    let print = |name| id(name).unwrap();
    let corp = Piles {
        credits: 12,
        hand: vec![print("complete_image")],
        deck: vec![print("hedge_fund")],
        discard: vec![],
        scored: vec![],
    };
    let runner = Piles {
        credits: 6,
        hand: vec![print("sure_gamble")],
        deck: vec![print("diesel")],
        discard: vec![],
        scored: vec![print("send_a_message")],
    };
    let decks = [
        Deck {
            identity: print(identity),
            format: format.to_owned(),
            copies: [corp.hand.as_slice(), &corp.deck, &runner.scored].concat(),
        },
        Deck {
            identity: print("the_catalyst_convention_breaker"),
            format: format.to_owned(),
            copies: [runner.hand.as_slice(), &runner.deck].concat(),
        },
    ];
    let lists = pile(&decks);
    let mut game = Start {
        active: Corp,
        turn: 2,
        clicks: 3,
        corp,
        runner,
        rig: vec![],
        servers: vec![],
    }
    .open("format-forecast", decks)
    .unwrap();
    game.last_runner.successful.ensure_total(1);
    (game, lists)
}

#[test]
fn the_next_naming_prompt_in_a_forecast_uses_the_announced_pool() {
    for (format, bellona, emp) in [
        ("standard", false, false),
        ("open", true, false),
        ("unlimited", true, true),
    ] {
        let (mut g, lists) = action_window("jinteki_restoring_humanity", format);
        let (v, _, mut branch) = sample(&mut g, &lists);
        assert_eq!(v.pool.format.as_deref(), Some(format));
        assert_eq!(branch.view.pool, v.pool);
        let names = |game: &mut Game| {
            play(game, "play", Some("complete_image"), None);
            game.actions()
        };
        let forecast = names(&mut branch.game);
        assert_eq!(forecast, names(&mut g));
        assert!(forecast.contains(&Action::Name(id("sure_gamble").unwrap())));
        assert_eq!(
            forecast.contains(&Action::Name(id("bellona").unwrap())),
            bellona
        );
        assert_eq!(
            forecast.contains(&Action::Name(id("emp_device").unwrap())),
            emp
        );
    }
}

#[test]
fn a_shared_six_point_goal_applies_the_identity_modifier_only_once() {
    let (mut g, lists) = action_window("harmony_medtech_biomedical_pioneer", "unlimited");
    let (_, _, branch) = sample(&mut g, &lists);
    assert_eq!(branch.game.goal, 7);
    assert_eq!(branch.view.corp.goal, 6);
    assert_eq!(branch.view.runner.goal, 6);
}

#[test]
fn an_earlier_public_pool_keeps_its_subtype_vocabulary_and_rejects_stale_worlds() {
    let (mut g, lists) = action_window("jinteki_restoring_humanity", "open");
    g.pool_version = 4;
    let (_, worlds, branch) = sample(&mut g, &lists);
    let old = branch.game.pool_scope().unwrap();
    assert_eq!(old.version(), 4);
    assert!(!old.ice_subtypes().contains(&"psi"));
    g.pool_version = 5;
    let (current, _, branch) = sample(&mut g, &lists);
    assert!(
        branch
            .game
            .pool_scope()
            .unwrap()
            .ice_subtypes()
            .contains(&"psi")
    );
    assert!(worlds[0].branch(&current).is_none());
}

#[test]
fn mixed_format_forecasts_keep_the_public_union_private_about_who_brought_each_list() {
    let (mut g, lists) = position(Corp, json!(["hedge_fund"]), json!([]), json!([]));
    let edition = "history:standard-rebellion_without_rehearsal:standard_ban_list_24_12";
    let reboot = "history:reboot-new_normal:";
    let mixed = format!("mixed:{reboot}");
    for (a, b, effective) in [
        ("standard", "standard", None),
        (edition, edition, Some(edition)),
        (edition, "open", Some("unlimited")),
        (reboot, "open", Some(mixed.as_str())),
    ] {
        g.formats = [a.into(), b.into()];
        let (v, _, branch) = sample(&mut g, &lists);
        assert_eq!(v.pool.format.as_deref(), effective);
        assert_eq!(branch.view.pool, v.pool);
        assert_eq!(
            branch.game.pool_scope().unwrap().public_prints(),
            g.pool_scope().unwrap().public_prints()
        );
        g.formats.swap(0, 1);
        assert_eq!(observe(&g).pool, v.pool);
    }
}
