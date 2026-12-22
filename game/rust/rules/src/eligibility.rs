//! Paid menus and execution share a live check. Do not cache eligibility
//! across a target change, a funding decision or checkpoint restoration.
use crate::{Action, Game, Piece, Side, corp_extra, definition, pay};
use trace7_cards::{Ability, Cost, eligibility::Facts};

#[derive(Clone, Copy)]
struct Position<'a> {
    game: &'a Game,
    source: &'a Piece,
}

impl Facts for Position<'_> {
    fn has_heap(&self) -> bool {
        !self.game.runner.discard.is_empty()
    }

    fn has_stack(&self) -> bool {
        !self.game.runner.deck.is_empty()
    }

    fn can_charge(&self) -> bool {
        self.game.rig.iter().any(|p| p.power > 0)
    }

    fn attacking_other_server(&self) -> bool {
        self.game
            .run
            .as_ref()
            .and_then(|run| self.game.server(&run.server))
            .is_some_and(|site| {
                !site
                    .root
                    .iter()
                    .chain(&site.ice)
                    .any(|p| p.uid == self.source.uid)
            })
    }

    fn can_swap(&self) -> bool {
        corp_extra::campaign::swappable(self.game).next().is_some()
    }
}

impl Position<'_> {
    fn affordable(&self, ability: &Ability) -> bool {
        if ability.once && self.source.used == Some(self.game.serial) {
            return false;
        }
        match (self.source.id.card().side, ability.cost) {
            (_, Cost::RemoveSelf) => true,
            (Side::Corp, Cost::Agenda(n)) => self.source.agenda >= i16::from(n),
            (Side::Corp, Cost::RemoveTag) => self.game.runner.tags > 0,
            (Side::Runner, Cost::Pay(n) | Cost::TrashAndPay(n)) => {
                n == 0 || (n > 0 && n <= pay::ability(self.game, self.source.uid))
            }
            _ => false,
        }
    }
}

fn available<'a>(
    game: &'a Game,
    source: &'a Piece,
) -> impl Iterator<Item = (usize, &'static Ability)> + 'a {
    let position = Position { game, source };
    definition(source.id)
        .and_then(|rule| Some((rule.paid?, rule.abilities)))
        .into_iter()
        .flat_map(move |(eligible, abilities)| {
            abilities
                .iter()
                .enumerate()
                .filter(move |(index, a)| position.affordable(a) && eligible(*index, &position))
        })
}

pub(crate) fn paid(game: &Game, source: &Piece, index: usize) -> Option<&'static Ability> {
    available(game, source).find_map(|(i, a)| (i == index).then_some(a))
}

pub(crate) fn offer(game: &Game, source: &Piece, out: &mut Vec<Action>) {
    out.extend(available(game, source).map(|(index, _)| Action::Ability {
        uid: source.uid,
        index,
    }));
}
