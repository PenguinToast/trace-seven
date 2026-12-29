//! The source and the instruction it contributes are distinct. Keep the
//! label and explanation together until the consumer chooses a rendering.
//! Trigger keys, subject handles and live payout controls have no place
//! in the recorded description.
use super::*;
use crate::corp::temporary::DerezTarget;
use pending::location;

pub struct OrderedInstruction {
    print: PrintId,
    handle: String,
    label: Message,
    instruction: Option<Message>,
    preview: Option<Message>,
    key: Option<&'static str>,
    income: Option<i16>,
    subject: Option<String>,
}

impl OrderedInstruction {
    fn action(self) -> Value {
        let mut row = self.label.action("choice");
        row["id"] = self.print.name().into();
        row["card"] = self.handle.into();
        row["pickPurpose"] = "order".into();
        if let Some(key) = self.key {
            row["trigger"] = key.into();
        }
        if let Some(hint) = self.preview.or(self.instruction) {
            row["triggerMessage"] = hint.fields;
        }
        if let Some(subject) = self.subject {
            row["triggerSubject"] = subject.into();
        }
        if let Some(income) = self.income {
            row["triggerIncome"] = income.into();
        }
        row
    }

    /// The handle is a lookup key for the previous seat projection. Only
    /// a visible copy on that board may be tracked across replay frames.
    pub fn description(self) -> (PrintId, String, Value) {
        let text = if let Some(hint) = self.instruction {
            self.label.join(" · ", hint)
        } else {
            self.label
        };
        (self.print, self.handle, text.fields)
    }
}

pub(super) fn choice(g: &Game, a: &Action) -> Value {
    ordered_instruction(g, a).map_or(Value::Null, OrderedInstruction::action)
}

pub fn ordered_instruction(g: &Game, action: &Action) -> Option<OrderedInstruction> {
    use crate::Event::*;
    use runner::{Choice, Pending};
    match action {
        Action::Select(uid)
            if matches!(g.prompt.map(|p| p.effect), Some(Effect::ChooseReplacement)) =>
        {
            let sources = g.replacement_order()?;
            if !sources.contains(uid) {
                return None;
            }
            Some(entry(
                g,
                g.piece(*uid)?,
                None,
                Some("replaceBreach"),
                None,
                sources.iter().copied(),
            ))
        }
        Action::Select(uid)
        | Action::CorpChoice(crate::corp_extra::orders::Choice::OrderPart(uid, _)) => {
            corp_order(g, g.piece(*uid)?, action)
        }
        Action::Runner(a @ (Choice::Order(uid) | Choice::OrderPart(uid, _))) => {
            let Pending::Order { remaining } = g.runner_pending.as_ref()? else {
                return None;
            };
            let offered = remaining.iter().filter(|t| !t.deferred);
            let trigger = g.ordered_runner_trigger(a)?;
            let key = trigger.order_window().map(crate::OrderWindow::key);
            let p = g.order_piece(*uid)?;
            let public = trigger.public_subject(g);
            let title = public.map(|p| p.id).or_else(|| {
                if matches!(a, Choice::OrderPart(..)) && trigger.event == RunnerCardDrawn {
                    g.ordered_draw_subject(&crate::Action::Runner(a.clone()))
                } else {
                    None
                }
            });
            let mut row = entry(
                g,
                &p,
                Some(trigger.event),
                key,
                title,
                offered.map(|t| t.source),
            );
            if let Some(subject) = public {
                row.subject = Some(g.handle(subject));
            }
            if let Some(play) = trigger.original_source() {
                // The current hand slot may be private. The order menu
                // refers to the original play, just like its receipts.
                row.handle = g.journal_handle(play);
                if trigger.event == DelayedTurnEnd
                    && let Some(program) = public
                {
                    row.preview = Some(printed(program.id));
                }
                let mut same = remaining.iter().filter(|t| {
                    t.source == trigger.source
                        && t.event == trigger.event
                        && t.public_subject(g).map(|q| q.uid) == public.map(|q| q.uid)
                });
                if same.clone().nth(1).is_some()
                    && let Some(i) = same.position(|t| std::ptr::eq(t, trigger))
                {
                    row.label = printed(play.print).join(" · ", number("#{0}", i as i64 + 1));
                }
            }
            Some(row)
        }
        Action::Encounter(a @ (run::Choice::Order(_) | run::Choice::OrderPart(..))) => {
            let r = g.run.as_ref()?;
            let (uid, event) = r.order_source(a)?;
            let p = g.piece(uid)?;
            let mut row = entry(
                g,
                p,
                event,
                r.order_key(),
                None,
                r.pending_order(g).map(|(id, _)| id),
            );
            if let Some(text) = r.order_hint(g, a, p) {
                row.preview = Some(Message::from_text(text, Some(p.id)));
            }
            Some(row)
        }
        _ => None,
    }
}

fn corp_order(g: &Game, p: &Piece, action: &Action) -> Option<OrderedInstruction> {
    let event = g.ordered_event(action)?;
    let Effect::Order(window) = g.prompt?.effect else {
        return None;
    };
    // The menu names a shared window. Hints describe this occurrence's
    // own event, even when the window mixes several event types.
    let key = crate::OrderWindow::corp(event, window).map(crate::OrderWindow::key);
    let public = g.ordered_trigger_subject(action);
    let mut row = entry(
        g,
        p,
        Some(event),
        key,
        public
            .map(|s| s.id)
            .or_else(|| g.ordered_draw_subject(action)),
        g.order_occurrences().map(|(id, _)| id),
    );
    row.subject = public.map(|s| g.handle(s));
    if let Some(delay) = g.ordered_derez(action) {
        let text = match delay {
            DerezTarget::Ice { site, .. } if g.server(site).is_some() => {
                nested("Derez ice protecting {0}", server(site))
            }
            DerezTarget::Installation(card)
                if g.installed().any(|target| {
                    target.uid == card.uid && target.handle == card.handle && target.rezzed
                }) =>
            {
                let title = msg("Derez").join(" · ", printed(card.print));
                if let Some(position) = location(g, card.uid) {
                    title.join(" · ", position)
                } else {
                    title
                }
            }
            _ => {
                row.preview = Some(msg("No effect if resolved now."));
                return Some(row);
            }
        };
        row.instruction = Some(text);
    }
    Some(row)
}

fn copy_label(g: &Game, p: &Piece) -> Option<Message> {
    if p.id.card().side == Side::Corp {
        return location(g, p.uid);
    }
    let mut group = g.rig.iter().filter(|q| q.host == p.host);
    if let Some(uid) = p.host {
        let host = g.piece(uid)?;
        let title = if host.faceup || host.rezzed || host.id.card().side == g.side {
            printed(host.id)
        } else {
            location(g, uid)?
        };
        let n = group.position(|q| q.uid == p.uid)? + 1;
        return Some(Message {
            fields: json!({"key":"on {0} · {1}","args":{"0":title.fields,"1":n}}),
        });
    }
    // Count every face-up copy, including copies that have already resolved.
    let n = group
        .filter(|q| q.faceup && q.id == p.id)
        .position(|q| q.uid == p.uid)?;
    Some(number("#{0}", (n + 1) as i64))
}

fn entry(
    g: &Game,
    p: &Piece,
    event: Option<crate::Event>,
    key: Option<&'static str>,
    subject: Option<PrintId>,
    mut order: impl Iterator<Item = Uid>,
) -> OrderedInstruction {
    let mut label = printed(p.id);
    if order.any(|uid| uid != p.uid && g.piece(uid).is_some_and(|q| q.id == p.id))
        && let Some(suffix) = copy_label(g, p)
    {
        label = label.join(" · ", suffix);
    }
    if let Some(subject) = subject {
        label = label.join(" · ", printed(subject));
    }
    let mut row = OrderedInstruction {
        print: p.id,
        handle: g.handle(p),
        label,
        instruction: None,
        preview: None,
        key,
        income: None,
        subject: None,
    };
    if let Some((part, effective)) = event.and_then(|event| g.order_part(p, event)) {
        let text = Message::from_text(part.instruction, Some(p.id));
        row.key = Some(part.key);
        if !effective {
            row.preview = Some(text.clone().join(" · ", msg("No effect if resolved now.")));
        }
        row.instruction = Some(text);
    } else if let Some(quote) = event.and_then(|event| g.order_quote(p, event)) {
        row.income = quote.income;
        row.preview = Message::from_parts(quote.parts, p.id);
    }
    row
}
