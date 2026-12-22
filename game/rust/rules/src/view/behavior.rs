//! Render the same offer that affordability checks and execution consume.
use super::*;
use trace7_cards::{
    Event,
    behavior::{Damage, Decision, Detail, Label, Mode, Prompt},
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
        Prompt::Text(key) => msg(key),
        Prompt::Source => title(),
        Prompt::Number(key, n) => number(key, n),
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
        Label::Mode(&Mode {
            id,
            label,
            effect,
            ref detail,
            damage,
        }) => {
            let mut row = encounter::mode(msg(label), id);
            let detail = match detail {
                Detail::Text(key) => msg(key).fields,
                Detail::Count(key, n) => json!({"key":key,"args":{"n":n}}),
            };
            row["terms"] = json!({"effect":msg(effect).fields,"detail":detail});
            if let Some((kind, amount)) = damage {
                row["subEffect"] = json!({"damage":amount});
                if matches!(kind, Damage::Core) {
                    row["subEffect"]["core"] = true.into();
                }
            }
            row
        }
    }
}
