//! Legality is evaluated again on activation, including after funding or
//! restoration. Disabled hints consult the same predicates for the owner.
use crate::{Action, Game, Piece, Side, corp_extra, definition, pay};
use trace7_cards::{Ability, Cost, ability::Requirement};

impl Game {
    pub fn requirement_met(&self, source: &Piece, requirement: Requirement) -> bool {
        match requirement {
            Requirement::OwnTurn => self.active == source.id.card().side,
            Requirement::Untagged => self.runner.tags == 0,
            Requirement::Heap => !self.runner.discard.is_empty(),
            Requirement::Stack => !self.runner.deck.is_empty(),
            Requirement::CanCharge => self.rig.iter().any(|p| p.power > 0),
            Requirement::CanSwap => corp_extra::selection::swappable(self).next().is_some(),
            Requirement::OtherServer => self
                .run
                .as_ref()
                .and_then(|run| self.server(&run.server))
                .is_some_and(|site| {
                    !site
                        .root
                        .iter()
                        .chain(&site.ice)
                        .any(|p| p.uid == source.uid)
                }),
        }
    }

    pub(crate) fn meets_requirements(&self, source: &Piece, ability: &Ability) -> bool {
        !self.suppressed(source.uid)
            && (!ability.once || source.used != Some(self.serial))
            && ability
                .requirement
                .is_none_or(|r| self.requirement_met(source, r))
    }

    fn can_pay_ability(&self, source: &Piece, ability: &Ability) -> bool {
        if ability.encounter().is_some() || !self.meets_requirements(source, ability) {
            return false;
        }
        match (source.id.card().side, ability.cost) {
            (_, Cost::RemoveSelf) => true,
            (Side::Corp, Cost::Agenda(n)) => source.agenda >= i16::from(n),
            (Side::Corp, Cost::Advancement(n)) => source.advancement >= i16::from(n),
            (Side::Corp, Cost::RemoveTag) => self.runner.tags > 0,
            (Side::Runner, Cost::Pay(n) | Cost::TrashAndPay(n)) => {
                n == 0 || (n > 0 && n <= pay::ability(self, source.uid))
            }
            _ => false,
        }
    }
}

pub(crate) fn paid(game: &Game, source: &Piece, index: usize) -> Option<&'static Ability> {
    definition(source.id)?
        .abilities
        .get(index)
        .filter(|a| game.can_pay_ability(source, a))
}

pub(crate) fn offer(game: &Game, source: &Piece, out: &mut Vec<Action>) {
    let Some(rule) = definition(source.id) else {
        return;
    };
    for (index, ability) in rule.abilities.iter().enumerate() {
        if game.can_pay_ability(source, ability) {
            out.push(Action::Ability {
                uid: source.uid,
                index,
            });
        }
    }
}
