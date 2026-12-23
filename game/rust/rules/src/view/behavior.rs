//! Render the same offer that affordability checks and execution consume.
use super::*;
use trace7_cards::{
    Event,
    behavior::{Damage, Decision, Detail, Label, Prompt},
};

pub(super) fn question(g: &Game, uid: Uid, event: Event, v: &mut Value) -> Message {
    let title = || {
        g.piece(uid)
            .map_or_else(|| msg("this card"), |p| printed(p.id))
    };
    let prompt = match g.decision_for(uid, event) {
        Ok(Decision::Name { hint, .. }) => {
            v["naming"] = hint.name().into();
            return msg("Name a card");
        }
        Ok(Decision::Choose(prompt)) => prompt,
        _ => return title(),
    };
    match prompt.prompt {
        Prompt::Message(text) => Message::from_text(text, g.piece(uid).map(|p| p.id)),
        Prompt::Source => title(),
        Prompt::NumberAndSource(key, n) => {
            let source = title();
            Message {
                text: key
                    .replace("{0}", &n.to_string())
                    .replace("{1}", &source.text),
                fields: json!({"key":key,"args":{"0":n,"1":source.fields}}),
            }
        }
        Prompt::PayToTrigger => {
            let credits = prompt.yes.price.credits;
            let unit = if credits == 1 { "credit" } else { "credits" };
            let card = title();
            Message {
                text: format!("Pay {credits} {unit} to trigger {}?", card.text),
                fields: json!({"key":"Pay {0} to trigger {1}?","args":{"0":{"key":format!("{{n}} {unit}"),"args":{"n":credits}},"1":card.fields}}),
            }
        }
    }
}

pub(super) fn answer(g: &Game, uid: Uid, event: Event, yes: bool) -> Value {
    let Ok(Decision::Choose(choice)) = g.decision_for(uid, event) else {
        return Value::Null;
    };
    let branch = choice.branch(yes);
    match branch.label {
        Label::Answer => actions::answer(yes),
        Label::AnswerTerms { effect, cost } => {
            let print = g.piece(uid).map(|p| p.id);
            let mut row = actions::answer(yes);
            row["terms"] = json!({
                "effect": Message::from_text(*effect, print).fields,
                "cost": Message::from_text(*cost, print).fields,
            });
            row
        }
        Label::AnswerWith(label) => {
            let mut row = Message::from_text(label, g.piece(uid).map(|p| p.id)).action("choice");
            row["answer"] = yes.into();
            row
        }
        Label::Choice(label) => {
            Message::from_text(label, g.piece(uid).map(|p| p.id)).action("choice")
        }
        Label::Preview(label) => {
            if g.prompt.is_some() {
                return actions::answer(yes);
            }
            let mut row = msg(label).action("choice");
            row["answer"] = yes.into();
            row
        }
        Label::Purpose(purpose) => {
            let mut row = actions::answer(yes);
            row["pickPurpose"] = purpose.into();
            row
        }
        Label::Optional => {
            let mut row = actions::answer(yes);
            row["pickPurpose"] = "optional".into();
            row
        }
        Label::Prevent(kind, amount) => {
            let name = match kind {
                Damage::Core => "core",
                Damage::Net => "net",
                Damage::Meat => "meat",
            };
            corp::pay_or_damage(g, yes, amount, choice.yes.price.credits, name)
        }
        Label::Pay => encounter::payment(branch.price.credits),
        Label::TakeTags(n) => encounter::tag(n),
        Label::Described(label, terms) => {
            let source = g.piece(uid).map(|p| p.id);
            describe(
                Message::from_text(label, source).action("choice"),
                source,
                terms,
            )
        }
        Label::Mode { id, label, terms } => {
            let source = g.piece(uid).map(|p| p.id);
            let row = encounter::mode(Message::from_text(label, source), id);
            let Some(terms) = terms else { return row };
            describe(row, source, terms)
        }
    }
}

fn describe(
    mut row: Value,
    source: Option<trace7_catalog::PrintId>,
    terms: &trace7_cards::behavior::ModeTerms,
) -> Value {
    let detail = match terms.detail {
        Detail::Text(text) => Message::from_text(text, source).fields,
        Detail::Count(key, n) => json!({"key":key,"args":{"n":n}}),
    };
    row["terms"] =
        json!({"effect":Message::from_text(terms.effect, source).fields,"detail":detail});
    if terms.credit_gain {
        row["terms"]["creditGain"] = true.into();
    }
    if let Some((kind, amount)) = terms.damage {
        row["subEffect"] = json!({"damage":amount});
        if matches!(kind, Damage::Core) {
            row["subEffect"]["core"] = true.into();
        }
    }
    row
}
