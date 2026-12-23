//! Source attribution is public only for active charges on the chosen
//! server. Stack charges from multiple copies of the same print.
use super::*;
use run::fees::{self, Price};

fn pair(key: &str, left: Message, right: Message) -> Message {
    Message {
        text: key.replace("{0}", &left.text).replace("{1}", &right.text),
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
    Message {
        text: format!("{} + {}", time.text, money.text),
        fields: json!({"key":"{first} + {second}","args":{"first":time.fields,"second":money.fields}}),
    }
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
                text: format!("{clicks} clicks"),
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

pub(super) fn prompt(g: &Game, id: &str) -> Message {
    let Some(site) = g.server(id) else {
        return msg("Run");
    };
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
        .fold(prompt, |msg, (id, _)| msg.join(" · ", printed(id)))
}
