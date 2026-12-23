use super::*;
use trace7_rules::{Action, Game, puzzle::Position};

pub(super) fn opening(position: Position) -> Game {
    let mut g = position.open().unwrap();
    for _ in 0..4 {
        if g.actions().contains(&Action::Run("rd".into())) {
            return g;
        }
        g.apply(Action::Continue).unwrap();
    }
    panic!("No Runner action window");
}

pub(super) fn board(config: serde_json::Value) -> Game {
    opening(serde_json::from_value(config).unwrap())
}

pub(super) fn listed<'a>(list: &'a List) -> Context<'a> {
    Context {
        level: ARCHITECT,
        practice: true,
        opponent: Some(list),
        ..Default::default()
    }
}

#[cfg(test)]
mod launches;

#[cfg(test)]
mod preparation;

pub(super) mod actions;
mod contest;

mod audit;
