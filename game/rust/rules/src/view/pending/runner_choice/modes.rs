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

pub(super) fn offer(g: &Game, key: runner::Mode) -> Value {
    let Some(Pending::Modes(progress)) = g.runner_pending.as_ref() else {
        return Value::Null;
    };
    let Some((_, option)) = progress.option(g, key) else {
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

pub(super) fn prompt(g: &Game, progress: runner::Modes, v: &mut Value) -> Message {
    let Some(menu) = progress.menu(g) else {
        return msg("Choose one effect");
    };
    let limit = menu.limit(progress.passed.into());
    let rows = menu
        .choices
        .iter()
        .enumerate()
        .map(|(i, option)| {
            let taken = progress.picked & (1 << i) != 0;
            let label = label(option);
            let mut row = json!({
                "mode": option.id, "label": label.text,
                "labelMessage": label.fields, "taken": u8::from(taken)
            });
            if !taken && let Some(warning) = runner::mode_warning(g, option) {
                let warning = msg(warning);
                row["warning"] = warning.text.into();
                row["warningMessage"] = warning.fields;
            }
            row
        })
        .collect::<Vec<_>>();
    v["effectChoices"] = json!({"step": progress.count() + 1, "limit": limit, "rows": rows});
    match (progress.count(), menu.count) {
        (0, Count::IcePassed { one, many }) => {
            if progress.passed == 1 {
                msg(one)
            } else {
                number(many, progress.passed)
            }
        }
        (0, _) if limit == 1 => msg("Choose one effect"),
        (0, _) => msg("Choose what happens first"),
        _ if progress.count() + 1 == menu.choices.len() => msg("Resolve the last effect"),
        _ => msg("Choose a different effect"),
    }
}
