use super::*;
use crate::native::matches::board;
use trace7_live::manual::Binding;

fn install_atman(ice: &str, rezzed: bool, preferred: i16) -> Vec<String> {
    let m = fixture();
    let mut game = ManualMatch::from_puzzle(&json!({
        "id":"scope","side":"runner","target":{"kind":"points"},"clicks":4,
        "corp":{"identity":"the_syndicate_profit_over_principle","credits":5,"deck":["hedge_fund"]},
        "runner":{"identity":"the_catalyst_convention_breaker","credits":8,"hand":["atman"],"deck":["diesel"]},
        "servers":[{"id":"rd","ice":[{"id":ice,"rezzed":rezzed}]}]
    })).unwrap();
    for _ in 0..8 {
        let side = game.trusted_game().side;
        let actions = game.menu(side);
        if let Some(i) = actions
            .iter()
            .position(|a| matches!(a, Action::Install { .. }))
        {
            game.apply(side, game.revision(), i).unwrap();
            break;
        }
        let pass = actions.iter().position(|a| *a == Action::Continue).unwrap();
        game.apply(side, game.revision(), pass).unwrap();
    }
    let rows = board::menu(&m, &game, Runner);
    assert_eq!(
        rows.iter()
            .filter(|a| a["amountOffer"]["preferred"] == true)
            .map(|a| &a["mode"])
            .collect::<Vec<_>>(),
        [&json!(preferred)]
    );
    assert_eq!(
        rows.iter()
            .map(|a| a["mode"].as_i64().unwrap())
            .collect::<Vec<_>>(),
        [0, 1, 2, 3, 4, 5]
    );
    assert_eq!(game.trusted_game().runner.credits, 5);
    let keys = rows
        .iter()
        .map(|a| a["key"].as_str().unwrap().to_owned())
        .collect::<Vec<_>>();
    // Resuming an uncommitted menu regenerates the same prices. The
    // player can still spend a different amount from the suggestion.
    let at = Binding {
        seed: "puzzle/scope",
        key: &[42; 32],
        id: "scope",
        formats: ["puzzle"; 2],
        step: 0,
    };
    let (bytes, _) = at.save_step(&game, &(), None).unwrap();
    let frame = at.open_step(&bytes, None).unwrap();
    let (mut game, ()) = at.resume_step(&frame).unwrap();
    assert_eq!(board::menu(&m, &game, Runner), rows);
    let signed = SignedMenu::new(&m, &game, Runner);
    let pick = signed.authorize(&keys[2]).unwrap();
    assert_eq!(pick, 2);
    game.apply(Runner, game.revision(), pick).unwrap();
    assert_eq!(game.trusted_game().runner.credits, 3);
    assert_eq!(game.view(Runner).unwrap()["rig"][0]["strength"], 2);
    keys
}

#[test]
fn atman_suggestions_ignore_hidden_ice_and_never_bind_the_signed_choices() {
    let hidden = install_atman("ice_wall", false, 4);
    assert_eq!(hidden, install_atman("wall_of_static", false, 4));
    assert_eq!(hidden, install_atman("ice_wall", true, 1));
}
