//! Render the same offer that affordability checks and execution consume.
use super::*;
use crate::view::message::draw_warning;
use trace7_cards::{
    Event,
    behavior::{
        BranchChoice, Choice, Confirmation, Damage, Decision, Detail, Label, ModeWarning, Prompt,
    },
};

pub fn click_loss_message(n: u8) -> Value {
    click_loss(n).fields
}

pub(super) fn click_loss(n: u8) -> Message {
    number(
        if n == 1 {
            "Lose {0} click"
        } else {
            "Lose {0} clicks"
        },
        n,
    )
}

pub(super) fn question(
    g: &Game,
    uid: Uid,
    event: Event,
    v: &mut DecisionView,
    top_rd: Option<&Piece>,
) -> Message {
    let title = || {
        g.piece(uid)
            .map_or_else(|| msg("this card"), |p| printed(p.id))
    };
    let prompt = match g.decision_for(uid, event) {
        Ok(Decision::AssignServer) => {
            let Some(assignment) = g.piece(uid).and_then(|p| definition(p.id)?.assignment) else {
                return title();
            };
            return msg(if g.phase == Phase::Start {
                assignment.preview
            } else {
                assignment.prompt
            });
        }
        Ok(Decision::CardType { prompt, .. }) => return prompt.map_or_else(title, msg),
        Ok(Decision::FromHand { prompt, .. } | Decision::Identity { prompt, .. }) => {
            return msg(prompt);
        }
        Ok(Decision::Name { hint, .. }) => {
            v.selection.naming = Some(hint);
            return match hint {
                trace7_cards::behavior::Naming::Agenda => msg("Steal which agenda for free?"),
                _ => msg("Name a card"),
            };
        }
        Ok(Decision::Choose(prompt)) => prompt,
        _ => return title(),
    };
    choice_question(g, uid, prompt, v, top_rd)
}

fn choice_question(
    g: &Game,
    uid: Uid,
    prompt: Choice,
    v: &mut DecisionView,
    top_rd: Option<&Piece>,
) -> Message {
    let title = || {
        g.piece(uid)
            .map_or_else(|| msg("this card"), |p| printed(p.id))
    };
    match prompt.prompt {
        Prompt::OneMode(warnings) => {
            let source = g.piece(uid).map(|p| p.id);
            let mut rows = Vec::with_capacity(2);
            for (branch, warning) in [prompt.yes, prompt.no].into_iter().zip(warnings) {
                let BranchChoice::Mode { id, label, .. } = branch.choice else {
                    return title();
                };
                let label = Message::from_text(label, source);
                let warning = match warning {
                    Some(ModeWarning::Draw(n)) => draw_warning(g, n),
                    Some(ModeWarning::Message(text)) => Some(Message::from_text(text, source)),
                    None => None,
                };
                rows.push(selection::EffectRow {
                    mode: id,
                    label,
                    taken: 0,
                    warning,
                });
            }
            v.selection.effects = Some(selection::EffectChoices {
                step: 1,
                limit: Some(1),
                rows,
            });
            msg("Choose one effect")
        }
        Prompt::Message(text) => Message::from_text(text, g.piece(uid).map(|p| p.id)),
        Prompt::Source => title(),
        Prompt::TopRd(key) => top_rd.map_or_else(title, |p| nested(key, printed(p.id))),
        Prompt::AccessedCard => g
            .accessed_card()
            .and_then(|id| g.piece(id))
            .map_or_else(title, |p| printed(p.id)),
        Prompt::CardAndSource(key, id) | Prompt::SourceAndCard(key, id) => {
            let (first, second) = if matches!(prompt.prompt, Prompt::SourceAndCard(..)) {
                (title(), printed(id))
            } else {
                (printed(id), title())
            };
            Message {
                fields: json!({"key":key,"args":{"0":first.fields,"1":second.fields}}),
            }
        }
        Prompt::MessageAndSource(key, text) => {
            let subject = Message::from_text(text, g.piece(uid).map(|p| p.id));
            Message {
                fields: json!({"key":key,"args":{"0":subject.fields,"1":title().fields}}),
            }
        }
        Prompt::NumberAndSource(key, n) => {
            let source = title();
            Message {
                fields: json!({"key":key,"args":{"0":n,"1":source.fields}}),
            }
        }
        Prompt::PayToTrigger => {
            let credits = prompt.yes.price.credits;
            let card = title();
            Message {
                fields: json!({"key":"Pay {0} to trigger {1}?","args":{"0":credit_count(credits).fields,"1":card.fields}}),
            }
        }
    }
}

pub(super) fn answer(g: &Game, uid: Uid, event: Event, yes: bool) -> Value {
    card_answer(g, uid, event, yes, AnswerView::Button)
}

#[derive(Clone, Copy, PartialEq)]
pub(super) enum AnswerView {
    Button,
    Queued,
    Interrupted,
}

impl AnswerView {
    pub(super) fn intent(interrupted: bool) -> Self {
        if interrupted {
            Self::Interrupted
        } else {
            Self::Queued
        }
    }
}

pub(super) fn card_answer(g: &Game, uid: Uid, event: Event, yes: bool, view: AnswerView) -> Value {
    let choice = match g.decision_for(uid, event) {
        Ok(Decision::FromHand { optional: true, .. }) if !yes => return actions::decline(),
        Ok(Decision::Choose(choice)) => choice,
        _ => return Value::Null,
    };
    choice_answer(g, uid, choice, yes, view)
}

pub(super) fn choice_answer(
    g: &Game,
    uid: Uid,
    choice: Choice,
    yes: bool,
    view: AnswerView,
) -> Value {
    let branch = choice.branch(yes);
    // Queued generic Yes/No answers need their original question too.
    if view == AnswerView::Queued
        && matches!(
            branch.choice,
            BranchChoice::Confirm {
                label: Label::Answer,
                ..
            } | BranchChoice::Purpose(_, None)
        )
    {
        let prompt = choice_question(g, uid, choice, &mut DecisionView::default(), None);
        return prompt
            .join(" · ", actions::answer_message(yes))
            .action("choice");
    }
    let label = match branch.choice {
        BranchChoice::Confirm { label, .. } => label,
        BranchChoice::Purpose(purpose, caption) => {
            let mut row = if let Some(text) = caption {
                Message::from_text(text, g.piece(uid).map(|p| p.id)).action("choice")
            } else {
                actions::answer(yes)
            };
            row["answer"] = yes.into();
            row["pickPurpose"] = purpose.key().into();
            if yes && caption.is_none() && purpose == Confirmation::Purge && !g.has_purge_effect() {
                row["emptyPurge"] = true.into();
            }
            return row;
        }
        BranchChoice::Pay { show_effect } => {
            let amount = branch.price.credits;
            if show_effect {
                return encounter::payment(amount);
            }
            let mut row = encounter::mode(number("Pay {0}₡", amount), "pay");
            row["creditCost"] = amount.into();
            return row;
        }
        BranchChoice::TakeTags(n) => return encounter::tag(n),
        BranchChoice::Tag => {
            let mut row = encounter::mode(msg("Take 1 tag"), "tag");
            row["subEffect"] = json!({"tag": true});
            return row;
        }
        BranchChoice::EndRun(label) => {
            let mut row =
                encounter::mode(Message::from_text(label, g.piece(uid).map(|p| p.id)), "end");
            row["subEffect"] = json!({"end": "run"});
            return row;
        }
        BranchChoice::Mode { id, label, terms } => {
            let source = g.piece(uid).map(|p| p.id);
            let row = encounter::mode(Message::from_text(label, source), id);
            let Some(terms) = terms else { return row };
            return describe(row, source, terms);
        }
    };
    match label {
        Label::Answer => actions::answer(yes),
        Label::AnswerWithDetail { effect, detail } => {
            let print = g.piece(uid).map(|p| p.id);
            let mut row = actions::answer(yes);
            row["terms"] = json!({"effect":Message::from_text(effect,print).fields,
                "detail":Message::from_text(detail,print).fields});
            row
        }
        Label::AnswerEffect(effect) => {
            let mut row = actions::answer(yes);
            row["terms"]["effect"] = Message::from_text(effect, g.piece(uid).map(|p| p.id)).fields;
            if branch.ability_payment() {
                row["terms"]["cost"] = number("{0}₡", branch.price.credits).fields;
            }
            row
        }
        Label::ConfirmCost { effect, cost } => {
            let print = g.piece(uid).map(|p| p.id);
            let cost = Message::from_text(cost, print);
            let cost_fields = cost.fields.clone();
            let mut row = cost.action("choice");
            row["answer"] = yes.into();
            row["terms"] = json!({
                "effect": Message::from_text(effect, print).fields,
                "cost": cost_fields,
            });
            row
        }
        Label::AnswerTerms { effect, cost } => {
            let print = g.piece(uid).map(|p| p.id);
            let mut row = actions::answer(yes);
            row["terms"] = json!({
                "effect": Message::from_text(*effect, print).fields,
                "cost": Message::from_text(*cost, print).fields,
            });
            row
        }
        Label::PreventForClicks {
            clicks,
            kind,
            amount,
        } => {
            let cost = click_loss(clicks);
            let name = match kind {
                Damage::Core => "core",
                Damage::Meat => "meat",
                Damage::Net => "net",
            };
            let terms = json!({
                "cost":cost.fields,
                "effect":number("Prevent {0}",amount).fields,
                "prevention":{"amount":amount,"avoids":name},
            });
            let mut row = cost.action("choice");
            row["answer"] = yes.into();
            row["terms"] = terms;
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
            if view == AnswerView::Button && g.prompt.is_some() {
                return actions::answer(yes);
            }
            let mut row = Message::from_text(label, g.piece(uid).map(|p| p.id)).action("choice");
            row["answer"] = yes.into();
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
        Label::Described(label, terms) => {
            let source = g.piece(uid).map(|p| p.id);
            describe(
                Message::from_text(label, source).action("choice"),
                source,
                terms,
            )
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
