//! Some choices have no public discriminator beyond localized captions.
//! Compare their actual decision value, including declarations where the
//! legacy and current rule offer the same types in different orders.
use super::{Action, Game, Value, json};
use trace7_rules::{
    corp_extra::orders::Choice as Corp,
    runner::{Choice as Runner, Mode},
};

pub(super) fn value(g: &Game, aliases: &super::Aliases, action: &Action) -> Value {
    match action {
        Action::CorpChoice(Corp::OrderPart(..))
            if g.ordered_event(action) == Some(trace7_rules::Event::Forfeited) =>
        {
            let subject = g.ordered_trigger_subject(action).unwrap();
            json!(json!(["on/forfeit", &aliases[&g.uid(subject.uid)]]).to_string())
        }
        Action::CorpChoice(Corp::KeepRemote(site)) => json!(site),
        Action::CorpChoice(Corp::GainTypes(bits)) => {
            let mut types = trace7_rules::cards::ice::declared_types(*bits).collect::<Vec<_>>();
            types.sort_unstable();
            json!(types.join("/"))
        }
        Action::CorpChoice(Corp::Restrict(class)) => {
            use trace7_rules::cards::Class::*;
            json!(match class {
                Sentry => 0,
                CodeGate => 1,
                Barrier => 2,
                _ => panic!("invalid declaration {class:?}"),
            })
        }
        Action::Runner(Runner::Resource(trace7_rules::runner::resource::Choice::Card(uid))) => {
            json!(aliases[&g.uid(*uid)])
        }
        Action::Runner(Runner::Assign(None)) => json!("skip"),
        Action::Encounter(trace7_rules::run::Choice::Sub(i)) => {
            let run = g.run.as_ref().unwrap();
            let row = run.row_id(*i).unwrap();
            assert_eq!(run.row_index(row), Some(*i));
            let ice = &aliases[&g.uid(run.ice.unwrap())];
            json!(format!("sub/{ice}/{i}"))
        }
        Action::Install {
            server: Some(site), ..
        } => json!(site),
        Action::Encounter(trace7_rules::run::Choice::Decline) => json!("decline"),
        Action::Encounter(trace7_rules::run::Choice::Done) => json!("done"),
        Action::Encounter(trace7_rules::run::Choice::Redirect(target)) => json!(match target {
            trace7_rules::cards::Target::Hq => "hq",
            trace7_rules::cards::Target::Rd => "rd",
            _ => panic!("unexpected redirection"),
        }),
        Action::Name(id) => json!(id),
        Action::Answer(first) => json!(first),
        Action::CorpChoice(Corp::Decline) => json!("decline"),
        Action::CorpChoice(Corp::Shuffle) => json!("shuffle"),
        Action::CorpChoice(Corp::Type(kind)) => json!(kind),
        Action::CorpChoice(Corp::Bottom(bottom)) => json!(if *bottom { "bottom" } else { "top" }),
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
        Action::CorpChoice(Corp::IceSlot { server, position }) => json!([server, position]),
        Action::CorpChoice(Corp::Mode(mode)) => json!(mode.name()),
        Action::CorpChoice(Corp::Amount(n)) => json!(n),
        Action::Runner(Runner::Amount(n)) => json!(n),
        Action::Runner(Runner::Type(kind)) => json!(kind),
        Action::Runner(Runner::Mode(key)) => json!(match key {
            Mode::Gain => "gain",
            Mode::GainClick => "gain-click",
            Mode::CorpLoss => "corp-lose",
            Mode::TrashNextAccess => "trash-access",
            Mode::Load => "credit",
            Mode::RemoveTags => "remove-tag",
            Mode::Draw => "draw",
            Mode::Decline => "decline",
            other => panic!("unsupported reward {other:?}"),
        }),
        Action::Runner(Runner::Area(area)) => json!(match area {
            trace7_rules::cards::selection::ProgramArea::Stack => "stack",
            trace7_rules::cards::selection::ProgramArea::Heap => "heap",
            trace7_rules::cards::selection::ProgramArea::Grip => "grip",
        }),
        Action::Runner(Runner::Decline) => json!("decline"),
        _ => panic!("unsupported choice {action:?}"),
    }
}
