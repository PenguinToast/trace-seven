//! Legality is evaluated again on activation, including after funding or
//! restoration. Disabled hints consult the same predicates for the owner.
use crate::{Action, Game, Piece, Side, corp_extra, definition, pay};
use trace7_cards::{Ability, Cost, ability::Requirement};

impl Game {
    pub(crate) fn ability_counters(&self, p: &Piece) -> trace7_cards::ability::Counters {
        trace7_cards::ability::Counters {
            credits: p.credits,
            viruses: p.virus,
            installed_hq: self.installed_hq,
            power: p.power,
            advancement: p.advancement,
            bad_pub: self.bad_pub,
            runner_credits: self.runner.credits,
        }
    }

    pub fn requirement_met(&self, source: &Piece, requirement: Requirement) -> bool {
        match requirement {
            Requirement::OwnTurn => self.active == source.id.card().side,
            Requirement::Advancement(n) => source.advancement >= i16::from(n),
            Requirement::Untagged => self.runner.tags == 0,
            Requirement::Tagged => self.runner.tags > 0,
            Requirement::DuringRun => self.run.is_some(),
            Requirement::Archives => {
                !self.corp.discard.is_empty() || self.manual_windows[Side::Corp as usize]
            }
            Requirement::Rd => {
                !self.corp.deck.is_empty() || self.manual_windows[Side::Corp as usize]
            }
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
            (Side::Corp, Cost::Advancement(n) | Cost::TrashAndAdvance(n)) => {
                source.advancement >= i16::from(n)
            }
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

#[cfg(test)]
mod tests {
    use crate::{
        Action, Phase, Side,
        test_support::{install, restore, table},
    };

    #[test]
    fn cashing_out_uses_the_counters_before_the_card_leaves_play() {
        let mut g = table();
        g.active = Side::Corp;
        g.side = Side::Corp;
        g.corp.clicks = 3;
        let uid = install(&mut g, "grndl_refinery");
        g.piece_mut(uid).unwrap().advancement = 3;
        let before = g.corp.credits;
        let mut g = restore(&g);
        g.apply(Action::Ability { uid, index: 0 }).unwrap();
        assert_eq!(g.corp.credits, before + 12);
        assert_eq!(g.corp.clicks, 2);
        assert_eq!(g.corp.discard.last().unwrap().advancement, 0);
    }

    #[test]
    fn either_paid_mode_spends_its_own_advance_cost_and_trashes_the_source() {
        let mut g = table();
        g.phase = Phase::Response;
        g.side = Side::Corp;
        let uid = install(&mut g, "ngo_front");
        let one = Action::Ability { uid, index: 0 };
        let two = Action::Ability { uid, index: 1 };
        assert!(!g.actions().contains(&one));
        g.piece_mut(uid).unwrap().advancement = 1;
        assert!(g.actions().contains(&one));
        assert!(!g.actions().contains(&two));
        g.piece_mut(uid).unwrap().advancement = 2;
        let before = g.corp.credits;
        for (action, gain) in [(one, 5), (two, 8)] {
            let mut replay = restore(&g);
            replay.apply(action).unwrap();
            assert_eq!(replay.corp.credits, before + gain);
            assert!(replay.corp.discard.iter().any(|p| p.uid == uid));
        }
    }
}
