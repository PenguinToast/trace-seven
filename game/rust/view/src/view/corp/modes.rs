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
        Count, Menu, ModeId, Progress,
    },
};

fn label(benefit: Benefit, source: &Piece) -> Message {
    match benefit {
        Reveal { effect, detail, .. } => Message {
            fields: json!({"key":"{effect} · {detail}", "args":{"effect":msg(effect).fields,"detail":msg(detail).fields}}),
        },
        Targeted { label, .. } => msg(label),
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
        Advance(label)
        | AdvanceIce(label)
        | DrawThenShuffle(label)
        | DrawThenShuffleHand(label)
        | Install { label, .. } => msg(label),
        ReturnSource => nested("Return {0} to HQ", printed(source.id)),
        ReinstallIce => msg("Trash ice").join(" · ", msg("Install and rez for free")),
        ArrangeRd(3) => msg("Look at the top 3 cards of R&D"),
        ArrangeRd(n) => number("Look at the top {0} cards of R&D", n),
        PayToPurge(n) => number("Pay {0}₡", n).join(" · ", msg("Purge virus counters")),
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

fn empty_label(g: &Game, benefit: Benefit) -> Option<Message> {
    let Targeted {
        empty, requires, ..
    } = benefit
    else {
        return None;
    };
    (!g.has_mode_target(requires)).then(|| msg(empty))
}

pub(super) fn choice(g: &Game, key: ModeId) -> Value {
    let Some(source) = g
        .prompt
        .map(|p| p.source)
        .or_else(|| g.start_question().map(|q| q.source))
        .and_then(|uid| g.piece(uid))
    else {
        return Value::Null;
    };
    let Some(options) = menu(g, source.uid) else {
        return Value::Null;
    };
    let Some(benefit) = options.benefit(key) else {
        return Value::Null;
    };
    let id = key.name();
    if let Reveal { effect, detail, .. } = benefit {
        let mut row = label(benefit, source).action("choice");
        row["terms"] = json!({"effect":msg(effect).fields, "detail":msg(detail).fields});
        return row;
    }
    if matches!(benefit, Labeled(..)) {
        return label(benefit, source).action("choice");
    }
    if let Some(empty) = empty_label(g, benefit) {
        let mut row = encounter::mode(empty, id);
        row["terms"] =
            json!({"effect":label(benefit,source).fields,"detail":msg("No eligible cards").fields});
        return row;
    }
    let mut row = if matches!(options.count, Count::One(_)) {
        let mut row = label(benefit, source).action("choice");
        row["mode"] = id.into();
        row
    } else {
        encounter::mode(label(benefit, source), id)
    };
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
        DrawThenShuffle(_) | DrawThenShuffleHand(_) => draw_warning(g, 1),
        ReinstallIce
            if crate::corp_extra::orders::modes::reinstallation_targets(g)
                .next()
                .is_none() =>
        {
            Some(msg("No eligible ice"))
        }
        PayToPurge(n) if g.corp.credits < n => Some(crate::view::abilities::pair(
            "Requires {0}. You have {1} available.",
            "0",
            &number("{0}₡", n),
            "1",
            &number("{0}₡", g.corp.credits),
        )),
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

pub(super) fn prompt(
    g: &Game,
    v: &mut DecisionView,
    source: &Piece,
    progress: Progress,
) -> Message {
    let Some(menu) = menu(g, source.uid) else {
        return msg("Choose one effect");
    };
    let (limit, prompt) = match (menu.count, progress) {
        (Count::SecondAtThreat(min), _) => {
            if let Progress::AfterFirst(first) = progress {
                let Some((_, benefit)) = menu.other(first) else {
                    return msg("Choose one effect");
                };
                let text = empty_label(g, benefit).unwrap_or_else(|| label(benefit, source));
                return nested("Threat 3 · {0}?", text);
            }
            return msg(if g.corp.points.max(g.runner.points) >= min {
                "Choose one effect. Then you may use the other."
            } else {
                "Choose one effect"
            });
        }
        (Count::One(prompt), _) => {
            return prompt.map_or_else(|| printed(source.id), msg);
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
            (Some(usize::from(count)), prompt)
        }
        (Count::RepeatPerDefendedRemote(first), Progress::First) => (None, first),
        (_, Progress::Repeating { total, .. }) => {
            (Some(usize::from(total)), "Repeat or switch effects")
        }
        (Count::TwoDifferent, Progress::First) => (Some(2), "Choose what happens first"),
        (Count::TwoDifferent, _) => (Some(2), "Choose a different effect"),
        (Count::RepeatPerDefendedRemote(_), _) => (None, "Repeat or switch effects"),
    };
    let rows = menu
        .rows
        .iter()
        .copied()
        .filter(|(_, benefit)| visible(g, *benefit))
        .map(|(id, benefit)| selection::EffectRow {
            mode: id.name(),
            label: label(benefit, source),
            taken: progress.taken(id),
            warning: if progress.available(id) {
                warning(g, menu, benefit)
            } else {
                None
            },
        })
        .collect();
    v.selection.effects = Some(selection::EffectChoices {
        step: progress.step(),
        limit,
        rows,
    });
    msg(prompt)
}
