//! The same printed alternatives drive both the actionable menu and the
//! complete progress display. Taken alternatives have no stale warnings.
use super::*;
use trace7_cards::modes::{Count, Label, OptionText};

fn label(option: &OptionText) -> Message {
    match option.label {
        Label::Text(text) => msg(text),
        Label::Number(key, n) => number(key, n),
    }
}

pub(in crate::view::pending) fn offer(g: &Game, choice: &Choice) -> Value {
    let Some(plan) = g
        .runner_pending
        .as_ref()
        .and_then(|p| runner::mode_plan(g, p))
    else {
        return Value::Null;
    };
    let index = match choice {
        Choice::Mode(key) => plan.menu.slot(*key),
        Choice::Resource(crate::resource::Choice::Choose(i)) => Some(*i),
        _ => None,
    };
    let Some((_, option)) = plan.remaining().find(|(i, _)| Some(*i) == index) else {
        return Value::Null;
    };
    let mut row = encounter::mode(label(option), option.id);
    if let Some(terms) = option.terms {
        let mut fields = json!({"effect":terms.effect.map_or_else(||row["labelMessage"].clone(),|text|msg(text).fields)});
        if let Some(detail) = terms.detail {
            fields["detail"] = msg(detail).fields;
        }
        if let Some(cue) = terms.cue {
            fields["cue"] = cue.into();
        }
        row["terms"] = fields;
    }
    row
}

pub(in crate::view::pending) fn prompt(g: &Game, v: &mut Value) -> Message {
    let Some(plan) = g
        .runner_pending
        .as_ref()
        .and_then(|p| runner::mode_plan(g, p))
    else {
        return msg("Choose one effect");
    };
    let rows=plan.menu.choices.iter().enumerate().map(|(i,option)|{
        let taken=plan.used&(1<<i)!=0;
        let label=label(option);
        let mut row=json!({"mode":option.id,"label":label.text,"labelMessage":label.fields,"taken":u8::from(taken)});
        if !taken && let Some(warning)=runner::mode_warning(g,option){
            let warning=msg(warning);
            row["warning"]=warning.text.into();
            row["warningMessage"]=warning.fields;
        }
        row
    }).collect::<Vec<_>>();
    v["effectChoices"] = json!({"step":plan.count()+1,"limit":plan.limit(),"rows":rows});
    match (plan.count(), plan.menu.count) {
        (0, Count::IcePassed { one, many }) => {
            if plan.passed == 1 {
                msg(one)
            } else {
                number(many, plan.passed)
            }
        }
        (0, _) if plan.limit() == 1 => msg("Choose one effect"),
        (0, _) => msg("Choose what happens first"),
        _ if plan.remaining().count() == 1 => msg("Resolve the last effect"),
        _ => msg("Choose a different effect"),
    }
}
