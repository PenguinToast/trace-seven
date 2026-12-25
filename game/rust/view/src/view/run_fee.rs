//! Source attribution is public only for active charges on the chosen
//! server. Stack charges from multiple copies of the same print.
use super::*;
use run::fees::{self, Price};

fn pair(key: &str, left: Message, right: Message) -> Message {
    Message {
        fields: json!({"key":key,"args":{"0":left.fields,"1":right.fields}}),
    }
}

fn payment(cost: Price) -> Message {
    let money = number("{0}₡", cost.credits);
    if cost.clicks == 0 {
        return money;
    }
    let time = number("{0}[click]", cost.clicks);
    if cost.credits == 0 {
        return time;
    }
    abilities::plus(time, money)
}

fn group(charges: impl Iterator<Item = (PrintId, Price)>) -> Vec<(PrintId, Price)> {
    let mut grouped: Vec<(PrintId, Price)> = Vec::new();
    for (id, cost) in charges {
        if let Some((_, n)) = grouped.iter_mut().find(|(print, _)| *print == id) {
            n.add(cost);
        } else {
            grouped.push((id, cost));
        }
    }
    grouped
}

fn explain(row: &mut Value, lines: Vec<(PrintId, Price)>) {
    let explanation = if let [(print, n)] = lines.as_slice() {
        Some(printed(*print).join("\n", nested("Additional cost · {0}", payment(*n))))
    } else {
        lines
            .into_iter()
            .map(|(id, c)| printed(id).join(" +", payment(c)))
            .reduce(|a, b| a.join("\n", b))
    };
    if let Some(explanation) = explanation {
        row["costExplanation"] = explanation.fields;
    }
}

pub(super) fn explain_play(g: &Game, row: &mut Value) {
    let lines = group(
        g.play_taxes()
            .map(|(id, credits)| (id, Price { credits, clicks: 0 })),
    );
    explain(row, lines);
}

pub(super) fn action(g: &Game, id: &str) -> Value {
    let mut label = nested("Run {0}", server(id));
    let Some(site) = g.server(id) else {
        return Value::Null;
    };
    let price = fees::basic(g, site);
    if price.credits > 0 {
        label = label.priced(price.credits);
    }
    if price.clicks > 0 {
        let clicks = price.clicks.saturating_add(1);
        label = label.join(
            " · ",
            Message {
                fields: json!({"key":"{n} clicks","args":{"n":clicks}}),
            },
        );
    }
    let mut row = label.action("run");
    row["server"] = id.into();
    if price.credits > 0 {
        row["creditCost"] = price.credits.into();
    }
    if price.clicks > 0 {
        row["clickCost"] = price.clicks.saturating_add(1).into();
    }
    if !price.free() {
        let lines = group(fees::sources(g, site, true));
        explain(&mut row, lines);
    }
    row
}

pub(super) fn warning(w: fees::RunWarning) -> Message {
    use fees::RunWarning::*;
    let (id, key) = match w {
        AlreadyRan => return msg("Cannot run this server again this turn."),
        NoMoreRuns => return msg("No more runs this turn."),
        NeedAgenda(id) => (id, "Trash an agenda from your score area"),
        FirstCentral(id) => (
            id,
            "The first run each turn cannot be made against a remote server.",
        ),
        NeedHq(id) => (id, "Run on HQ successfully first."),
        NoProtectedServer => return msg("No server has ice."),
        NoAffordableServer => return msg("No affordable server for this run"),
    };
    printed(id).join("\n", msg(key))
}

fn join(messages: Vec<Message>, separator: &str) -> Message {
    if messages.len() == 1 {
        return messages.into_iter().next().unwrap();
    }
    let mut fields = json!({"key":"@join","args":{"separator":separator}});
    for (i, message) in messages.into_iter().enumerate() {
        fields["args"][i.to_string()] = message.fields;
    }
    Message { fields }
}

pub(super) fn unavailable(offer: &fees::Offer<'_>) -> Message {
    let mut lines: Vec<_> = offer.short.iter().map(shortfall).collect();
    if let Some(blocked) = offer.blocked {
        lines.push(warning(blocked));
    }
    let paid = payment(offer.spent);
    let cost = if offer.refund == 0 {
        nested("You’ll still spend {0}.", paid)
    } else {
        pair(
            "You’ll spend {0} and regain {1}.",
            paid,
            number("{0}[click]", offer.refund),
        )
    };
    lines.push(if offer.once {
        cost.join(" ", msg("You can’t use this ability again this turn."))
    } else {
        cost
    });
    if let Some(cost) = offer.commitment {
        lines.push(Message::from_text(cost, None));
    }
    join(lines, "\n")
}

fn shortfall(short: &fees::Shortfall<'_>) -> Message {
    let reason = pair(
        "You’ll be {0} short to run {1}.",
        payment(short.missing),
        server(short.server),
    );
    let titles = short.sources.iter().copied().map(printed).collect();
    join(titles, " + ").join("\n", reason)
}

pub(super) fn picker(g: &Game, id: &str, row: &mut Value) {
    let Some(site) = g.server(id) else { return };
    if let Some(missing) = fees::shortfall(g, site) {
        row["secondary"] = true.into();
        row["playWarningMessage"] = shortfall(&missing).fields;
    } else {
        explain(row, group(fees::sources(g, site, false)));
    }
}

pub(super) fn prompt(g: &Game, id: &str) -> Message {
    let Some(site) = g.server(id) else {
        return msg("Run");
    };
    if let Some(reason) = fees::prohibition(g, site) {
        return warning(reason);
    }
    let price = fees::quote(g, site);
    let time = number(
        if price.clicks == 1 {
            "{0} click"
        } else {
            "{0} clicks"
        },
        price.clicks,
    );
    let cost = if price.credits == 0 {
        time
    } else {
        let money = number(
            if price.credits == 1 {
                "{0} credit"
            } else {
                "{0} credits"
            },
            price.credits,
        );
        if price.clicks == 0 {
            money
        } else {
            pair("{0} and {1}", money, time)
        }
    };
    let question = if price.can_pay(g, false) {
        "Pay {0} to run {1}?"
    } else {
        "You can’t pay {0} to run {1}."
    };
    let prompt = pair(question, cost, server(id));
    group(fees::sources(g, site, false))
        .into_iter()
        .fold(prompt, |msg, (id, _)| {
            let identity = &g.corp.identity;
            let source = if id == identity.id {
                Message {
                    fields: message::identity_title(id, identity.face),
                }
            } else {
                printed(id)
            };
            msg.join(" · ", source)
        })
}
