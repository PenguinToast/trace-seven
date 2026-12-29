//! Resolve a printed mode and any empty-target variant from the position
//! before the choice. The game never reads translated captions or a board.
use crate::{
    Action, Effect, Game, Side,
    corp_extra::orders::{Choice, modes},
};
use trace7_cards::{
    ability::Text,
    behavior::{BranchChoice, Decision},
    orders::modes::{Benefit, Target},
};

impl Game {
    pub fn has_mode_target(&self, target: Target) -> bool {
        self.installed().any(|p| match target {
            Target::Advanceable => p.id.card().side == Side::Corp && self.advanceable(p),
            Target::Virus => p.virus > 0,
        })
    }

    /// A mode keeps its identity whether the printed instruction has a
    /// fixed caption or quotes a live quantity. Disclosure is per viewer.
    pub fn printed_choice(&self, action: &Action) -> Option<(&'static str, Text)> {
        let prompt = self.prompt?;
        match (prompt.effect, action) {
            (
                Effect::EncounterOffer,
                Action::Encounter(crate::run::Choice::Alternative(
                    trace7_cards::ice::Alternative::PayTags(1),
                )),
            ) => Some(("tag", Text::Key("Take 1 tag"))),
            (Effect::RezPayment(_), Action::Answer(yes))
                if matches!(
                    self.rez_cost(prompt.source),
                    Some(trace7_cards::rez::Cost::BadPublicityOrTag)
                ) =>
            {
                Some(if *yes {
                    ("publicity", Text::Key("Take 1 bad publicity"))
                } else {
                    ("tag", Text::Key("Remove 1 tag"))
                })
            }
            (Effect::Resolve(event), Action::Answer(yes)) => {
                let Decision::Choose(options) = self.decision_for(prompt.source, event).ok()?
                else {
                    return None;
                };
                let BranchChoice::Mode { id, label, .. } = options.branch(*yes).choice else {
                    return None;
                };
                Some((id, label))
            }
            (_, Action::CorpChoice(Choice::Mode(id))) => {
                let Benefit::Targeted {
                    requires,
                    empty_mode: Some(empty_mode),
                    label,
                    empty,
                    ..
                } = modes::menu(self, prompt.source)?.benefit(*id)?
                else {
                    return None;
                };
                Some(if self.has_mode_target(requires) {
                    (id.name(), Text::Key(label))
                } else {
                    (empty_mode, Text::Key(empty))
                })
            }
            _ => None,
        }
    }
}
