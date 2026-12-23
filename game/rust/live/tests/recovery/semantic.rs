//! Some choices have no public discriminator beyond localized captions.
//! Compare their actual decision value, including declarations where the
//! legacy and current rule offer the same types in different orders.
use super::{Action, Game, Value, json};
use trace7_rules::{
    Effect,
    cards::{behavior::Decision, selection::Prediction},
    corp_extra::orders::Choice as Corp,
    effects,
    runner::{self, Choice as Runner, Pending},
};

pub(super) fn value(g: &Game, action: &Action) -> Value {
    let effect = g.prompt.map(|p| p.effect);
    match action {
        Action::Answer(first) => json!(first),
        Action::CorpChoice(Corp::RevealGrip(grip)) => json!(if *grip { "grip" } else { "stack" }),
        Action::CorpChoice(Corp::Type(kind)) => json!(kind),
        Action::CorpChoice(Corp::Memory {
            virus,
            chess,
            utility,
        }) => json!(if *utility == 0 {
            format!("{virus}/{chess}")
        } else {
            format!("{virus}/{chess}/{utility}")
        }),
        Action::CorpChoice(Corp::MoveTo(site))
        | Action::Runner(Runner::Run(site) | Runner::Assign(Some(site))) => json!(site),
        Action::Runner(Runner::Subtype(subtype)) => json!(subtype),
        Action::CorpChoice(Corp::Partition(mask) | Corp::ChooseGroup(mask)) => {
            json!(mask.to_string())
        }
        Action::CorpChoice(Corp::Amount(n)) => match effect {
            Some(Effect::Inspect(step)) => json!(effects::inspect::types(step)[*n as usize]),
            _ => json!(n),
        },
        Action::Runner(Runner::Amount(n)) => {
            let index = *n as usize;
            match (&g.runner_pending, effect) {
                (Some(Pending::Reward { source }), _) => {
                    match g.rewards(*source).unwrap().options[index].effect {
                        Some(Effect::Gain(_)) => json!("gain"),
                        Some(Effect::RemoveTags(_)) => json!("remove-tag"),
                        Some(Effect::Draw(_)) => json!("draw"),
                        None => json!("decline"),
                        other => panic!("unsupported reward {other:?}"),
                    }
                }
                (
                    Some(Pending::Temporary {
                        prompt: runner::ProgramPrompt::ChoosePile,
                        ..
                    }),
                    _,
                ) => json!(["stack", "heap"][index]),
                (Some(Pending::ChooseInstallType { .. }), _) => {
                    json!(runner::set_aside::TYPES[index].0)
                }
                (_, Some(Effect::Resolve(event))) => {
                    let source = g.prompt.unwrap().source;
                    let Decision::CardType { kinds, .. } = g.decision_for(source, event).unwrap()
                    else {
                        panic!("expected a card type declaration")
                    };
                    json!(kinds[index])
                }
                (_, Some(Effect::Predict(Prediction::NameClass))) => {
                    json!(effects::prediction::CLASSES[index].subtype().unwrap())
                }
                _ => json!(n),
            }
        }
        _ => panic!("unsupported choice {action:?}"),
    }
}
