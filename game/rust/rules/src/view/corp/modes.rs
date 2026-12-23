//! Repeat choices are part of the actor's decision, including warnings.
//! Recompute targets after the preceding benefit has settled.
use super::*;
use crate::corp_extra::orders::{
    install,
    modes::{limit, menu, visible},
};
use crate::view::message::draw_warning;
use trace7_cards::{
    ability::Text,
    orders::modes::{
        Benefit::{self, *},
        Count, Menu, Progress,
    },
};

fn label(benefit: Benefit, source: &Piece) -> Message {
    match benefit {
        Labeled(text, _) => Message::from_text(text, Some(source.id)),
        Credits(n) => number("Gain {0}₡", n),
        Draw(1) => msg("Draw 1 card"),
        Draw(n) => number("Draw {0} cards", n),
        Clicks(n) => nested(
            "Gain {0}",
            Message::from_text(
                Text::Count(if n == 1 { "{n} click" } else { "{n} clicks" }, n.into()),
                None,
            ),
        ),
        Advance(label) | AdvanceIce(label) | DrawThenShuffle(label) | Install { label, .. } => {
            msg(label)
        }
        ReturnSource => nested("Return {0} to HQ", printed(source.id)),
    }
}

pub(super) fn done(g: &Game) -> Value {
    let first = g.prompt.is_none_or(|p| {
        matches!(
            p.effect,
            Effect::Corp(CorpEffect::Orders(trace7_cards::Orders::Modes(
                Progress::First
            )))
        )
    });
    encounter::mode(msg(if first { "Skip all" } else { "Done" }), "done")
}

pub(super) fn choice(g: &Game, index: u8) -> Value {
    let Some(source) = g
        .prompt
        .map(|p| p.source)
        .or_else(|| g.start_question().map(|q| q.source))
        .and_then(|uid| g.piece(uid))
    else {
        return Value::Null;
    };
    let Some((id, benefit)) = menu(g, source.uid)
        .and_then(|menu| menu.rows.get(usize::from(index)))
        .copied()
    else {
        return Value::Null;
    };
    if matches!(benefit, Labeled(..)) {
        return label(benefit, source).action("choice");
    }
    let mut row = encounter::mode(label(benefit, source), id);
    let effect = &row["labelMessage"];
    row["terms"] = match benefit {
        Credits(_) => json!({"effect":effect,"creditGain":true}),
        Draw(_) => json!({"effect":effect,"cue":"draw"}),
        Clicks(n) => json!({"effect":nested("Gain {0}",number("{0}[click]",n)).fields}),
        _ => return row,
    };
    row
}

fn warning(g: &Game, menu: &'static Menu, benefit: Benefit) -> Option<Message> {
    match benefit {
        Install { empty, .. }
            if !g.corp.hand.iter().any(|p| {
                menu.install
                    .as_ref()
                    .is_some_and(|spec| install::eligible(g, spec, p))
            }) =>
        {
            Some(msg(empty))
        }
        Draw(n) => draw_warning(g, n),
        DrawThenShuffle(_) => draw_warning(g, 1),
        Advance(_)
            if !g
                .installed()
                .any(|p| p.id.card().side == Side::Corp && g.advanceable(p)) =>
        {
            Some(msg("No target"))
        }
        _ => None,
    }
}

pub(super) fn prompt(g: &Game, v: &mut Value, source: &Piece, progress: Progress) -> Message {
    let Some(menu) = menu(g, source.uid) else {
        return msg("Choose one effect");
    };
    let rows=menu.rows.iter().enumerate().filter(|(_,(_,benefit))|visible(g,*benefit)).map(|(i,&(id,benefit))|{
        let label=label(benefit,source);
        let mut row=json!({"mode":id,"label":label.text,"labelMessage":label.fields,"taken":progress.taken(i)});
        if progress.available(i) && let Some(warning)=warning(g,menu,benefit) {
            row["warning"]=warning.text.into();
            row["warningMessage"]=warning.fields;
        }
        row
    }).collect::<Vec<_>>();
    v["effectChoices"] = json!({"step":progress.step(),"rows":rows});
    let (limit, prompt) = match (menu.count, progress) {
        (Count::One, _) => {
            if let Some(object) = v.as_object_mut() {
                object.remove("effectChoices");
            }
            return printed(source.id);
        }
        (Count::MoreIfOnlyAsset { one, many, .. }, _) => {
            let count = limit(g, source.uid, progress).unwrap_or(1);
            let prompt = if count == 1 {
                one
            } else if progress.step() == 1 {
                many
            } else {
                "Choose a different effect"
            };
            (u16::from(count), prompt)
        }
        (Count::RepeatPerDefendedRemote(first), Progress::First) => return msg(first),
        (_, Progress::Repeating { total, .. }) => (total, "Repeat or switch effects"),
        (Count::TwoDifferent, Progress::First) => (2, "Choose what happens first"),
        (Count::TwoDifferent, _) => (2, "Choose a different effect"),
        (Count::RepeatPerDefendedRemote(_), _) => {
            return msg("Repeat or switch effects");
        }
    };
    v["effectChoices"]["limit"] = limit.into();
    msg(prompt)
}
