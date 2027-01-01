//! Localized public announcements from recorded facts. The visible names of
//! the card and its source are independent of the choice that led here.
use super::{Fact, JournalEntry, Side, Source, attributed, language, row, rule, seat, site, title};
use serde_json::{Value, json};
use trace7_live::manual::{Kind, PrintId, view::printed_title};

fn pair(first: Value, second: Value) -> Value {
    json!({"key":"@join","args":{"0":first,"1":second,"separator":" · "}})
}

pub(super) fn puzzle(text: &str, community: bool) -> Value {
    // Authored titles can be catalog keys. Always interpolate player-supplied
    // text literally so neither placeholders nor @ directives are executed.
    let label = if community || text.starts_with('@') || text.contains('{') {
        json!({"key":"{0}", "args":{"0":text}})
    } else {
        language::msg(text)
    };
    let mut line = row("other", None, pair(language::msg("Puzzle"), label));
    line["cause"] = rule("turn");
    line
}

pub(super) fn install(
    card: Source,
    swap: bool,
    server: Option<&str>,
    public: bool,
    via: Option<PrintId>,
) -> Option<Value> {
    let side = card.print.card().side;
    let ice = !swap && card.print.card().kind == Kind::Ice;
    let message = if side == Side::Corp {
        let key = if swap {
            "Corp swaps a card in {server}"
        } else if ice {
            "Corp installs ice protecting {server}"
        } else {
            "Corp installs a card in {server}"
        };
        // Even the Corp's announcement names the destination, not the
        // unrezzed card. The private event carries the authorized identity.
        json!({"key":key,"args":{"server":site(server?)}})
    } else {
        let name = if public {
            title(card)
        } else {
            language::msg("a facedown card")
        };
        json!({"key":"Runner installs {card}", "args":{"card":name}})
    };
    Some(row(
        if ice { "ice" } else { "other" },
        Some(side),
        attributed(message, via),
    ))
}

pub(super) fn tags(
    side: Side,
    delta: i32,
    via: Option<PrintId>,
    basic: Option<i16>,
    purpose: Option<trace7_live::manual::TagPurpose>,
) -> Value {
    use trace7_live::manual::TagPurpose;
    let n = delta.unsigned_abs();
    let noun = if n == 1 { "{n} tag" } else { "{n} tags" };
    let tags = json!({"key":noun, "args":{"n":n}});
    let msg = if delta > 0 {
        attributed(
            json!({"key":"Runner takes {tags}","args":{"tags":tags}}),
            via,
        )
    } else if let Some(source) = via {
        let key = match purpose {
            Some(TagPurpose::Rez) => "removes {tags} to rez ice",
            Some(TagPurpose::EndRun) => "removes {tags} to end the run",
            None => "removes {tags}",
        };
        pair(
            json!({"key":format!("{} uses {{card}}",seat(side)),"args":{"card":printed_title(source)}}),
            json!({"key":key,"args":{"tags":tags}}),
        )
    } else {
        let key = match purpose {
            Some(TagPurpose::Rez) => "Corp removes {tags} to rez ice",
            Some(TagPurpose::EndRun) => "Corp removes {tags} to end the run",
            None if side == Side::Corp => "Corp removes {tags}",
            None => "Runner removes {tags}",
        };
        json!({"key":key,"args":{"tags":tags}})
    };
    let msg = if let Some(price) = basic {
        pair(
            msg,
            json!({"key":"{clicks} and {credits}","args":{
                "clicks":{"key":"{n} click","args":{"n":1}},
                "credits":super::credit_message(price.unsigned_abs())
            }}),
        )
    } else {
        msg
    };
    let mut line = row("tags", Some(side), msg);
    line["tagChange"] = if delta > 0 { "gain" } else { "loss" }.into();
    line
}

pub(super) fn trash(card: Option<Source>, via: Option<PrintId>, hand: Option<Side>) -> Value {
    let msg = match card {
        Some(card) => json!({"key":"Trashed {card}","args":{"card":title(card)}}),
        None => language::msg("Trashed a facedown card"),
    };
    let Some(side) = hand else {
        return row("other", None, attributed(msg, via));
    };
    let from = match side {
        Side::Runner => language::msg("From grip"),
        Side::Corp => json!({"key":"From {server}", "args":{"server":language::msg("HQ")}}),
    };
    let joined = match via {
        Some(source) => {
            json!({"key":"@join","args":{"0":msg,"1":from,"2":printed_title(source),"separator":" · "}})
        }
        None => pair(msg, from),
    };
    row("other", None, joined)
}

pub(super) fn run_end(entry: &JournalEntry) -> Value {
    let Fact::RunEnded {
        successful,
        stopped,
        via,
        ..
    } = &entry.fact
    else {
        unreachable!()
    };
    let mut side = Side::Runner;
    let label = if *successful {
        language::msg("Run ends · successful")
    } else if let Some((server, reason)) = stopped
        && reason.name() == "jack"
    {
        json!({"key":"Runner jacks out of {server}","args":{"server":site(server)}})
    } else if let Some(source) = via {
        // The journal captures only an explicitly public stopping source.
        side = source.print.card().side;
        json!({"key":"{card} ends the run","args":{"card":title(*source)}})
    } else {
        language::msg("Run ends")
    };
    row("run", Some(side), label)
}

pub(super) fn score(
    card: Source,
    side: Side,
    points: i16,
    kind: &str,
    via: Option<PrintId>,
) -> Value {
    let verb = match kind {
        "forfeit" => "forfeits {card}",
        "addToScore" => "adds {card} to the score area",
        "steal" => "steals {card}",
        _ => "scores {card}",
    };
    let mut msg = json!({"key":format!("{} {verb}",seat(side)),"args":{"card":title(card)}});
    if kind != "forfeit" {
        let key = if points.unsigned_abs() == 1 {
            "{n} point"
        } else {
            "{n} points"
        };
        msg = pair(
            msg,
            json!({"key":"{points}","args":{"points":{"key":key,"args":{"n":points}}}}),
        );
        if kind != "steal"
            && let Some(source) = via
        {
            msg["args"]["2"] = printed_title(source);
        }
    }
    row("score", Some(side), msg)
}

fn hidden_slot(game: &trace7_live::manual::Game, target: Source) -> Value {
    if game
        .piece(target.uid)
        .is_some_and(|p| p.handle == target.handle)
    {
        for s in &game.servers {
            if let Some(number) = s.installation_number(target.uid) {
                let server = match s.id.strip_prefix("remote") {
                    Some(n) => json!({"key":"Server {n}","args":{"n":n}}),
                    None => site(&s.id),
                };
                let zone = if target.print.card().kind == Kind::Ice {
                    "ice"
                } else {
                    "root"
                };
                return pair(
                    server,
                    json!({"key":format!("{zone} {{0}}"),"args":{"0":number}}),
                );
            }
        }
    }
    language::msg("Facedown card")
}

fn counter_public(w: &super::Writer<'_>, entry: &JournalEntry, card: Source) -> bool {
    match entry.fact {
        Fact::AdvancementMoved {
            to_public: Some(public),
            ..
        } => public,
        _ => w.public_uid(card).is_some(),
    }
}

pub(super) fn advance(
    w: &super::Writer<'_>,
    game: &trace7_live::manual::Game,
    entry: &JournalEntry,
    card: Source,
) -> Value {
    let message = if counter_public(w, entry, card) && w.stayed_rezzed(card) {
        json!({"key":"Corp advances {card}","args":{"card":title(card)}})
    } else {
        json!({"key":"Corp advances {server}","args":{"server":hidden_slot(game,card)}})
    };
    row("other", Some(Side::Corp), message)
}

pub(super) fn counter(w: &super::Writer<'_>, entry: &JournalEntry, label: &str) -> Value {
    use trace7_live::manual::CounterKind;
    let (card, kind, delta, remaining) = match entry.fact {
        Fact::Counter {
            card,
            kind,
            delta,
            remaining,
            ..
        } => (card, kind, delta, remaining),
        Fact::AdvancementMoved {
            to,
            amount,
            remaining,
            ..
        } => (to, CounterKind::Advancement, amount, remaining),
        _ => unreachable!(),
    };
    let public = counter_public(w, entry, card);
    let draw = match entry.fact {
        Fact::Counter {
            purpose:
                Some(trace7_live::manual::CounterPurpose::Draw {
                    requested,
                    cost,
                    remaining: 0,
                }),
            ..
        } => Some((requested, cost)),
        _ => None,
    };
    let n = draw.map_or(delta.unsigned_abs(), |(_, cost)| u16::from(cost));
    let suffix = if n == 1 { "counter" } else { "counters" };
    let name = if label == "badPub" {
        "bad publicity"
    } else {
        label
    };
    let units = json!({"key":format!("{{n}} {name} {suffix}"),"args":{"n":n}});
    if let Fact::Counter {
        purpose: Some(trace7_live::manual::CounterPurpose::PayWithStealth { credits }),
        ..
    } = entry.fact
    {
        let spend = if credits > 0 {
            let unit = if credits == 1 {
                "{n} stealth credit"
            } else {
                "{n} stealth credits"
            };
            json!({"key":"Runner spends {counter} and {credits}","args":{"counter":units,"credits":{"key":unit,"args":{"n":credits}}}})
        } else {
            json!({"key":"Runner spends {counter}","args":{"counter":units}})
        };
        return row(
            "other",
            Some(Side::Runner),
            attributed(spend, public.then_some(card.print)),
        );
    }
    if let Fact::Counter {
        purpose: Some(trace7_live::manual::CounterPurpose::Access { count, server }),
        ..
    } = entry.fact
    {
        let key = if count == 1 {
            "Runner spends {counter} for {n} extra {server} access"
        } else {
            "Runner spends {counter} for {n} extra {server} accesses"
        };
        let spend =
            json!({"key":key,"args":{"counter":units,"n":count,"server":site(server.id())}});
        return row(
            "run",
            Some(Side::Runner),
            attributed(spend, public.then_some(card.print)),
        );
    }
    if let Some((requested, _)) = draw {
        let key = if requested == 1 {
            "Runner spends {counter} to draw {n} card"
        } else {
            "Runner spends {counter} to draw {n} cards"
        };
        let spend = json!({"key":key,"args":{"counter":units,"n":requested}});
        return row(
            "other",
            Some(Side::Runner),
            attributed(
                spend,
                w.disclosure(entry).print().or(public.then_some(card.print)),
            ),
        );
    }
    if kind == CounterKind::Advancement && delta > 0 {
        let message = if public {
            json!({"key":"Corp places {counter} on {card}","args":{"counter":units,"card":title(card)}})
        } else {
            json!({"key":"Corp places {counter} on a facedown card","args":{"counter":units}})
        };
        let disclosure = w.disclosure(entry);
        let source = disclosure.print().filter(|_| !disclosure.same(card));
        return row("other", Some(Side::Corp), attributed(message, source));
    }
    let named = if public {
        title(card)
    } else {
        language::msg("a facedown card")
    };
    // Placement belongs to the public acting copy, even when the target
    // belongs to the opponent. The target still owns the balance change.
    if delta > 0
        && matches!(
            kind,
            CounterKind::Virus | CounterKind::Power | CounterKind::Agenda
        )
        && let Some(source) = w.counter_source(entry, card)
    {
        let side = source.card().side;
        let key = match side {
            Side::Runner => "Runner places {counter} on {card}",
            Side::Corp => "Corp places {counter} on {card}",
        };
        let placement = json!({"key":key,"args":{"counter":units,"card":named}});
        let category = if source.card().kind == Kind::Ice {
            "ice"
        } else {
            "other"
        };
        return row(category, Some(side), pair(printed_title(source), placement));
    }
    let signed = if delta > 0 { "+{0}" } else { "−{0}" };
    let balance = json!({"key":"{counter} ({n} total)","args":{"counter":{"key":signed,"args":{"0":units}},"n":remaining}});
    let category = if public && card.print.card().kind == Kind::Ice {
        "ice"
    } else {
        "other"
    };
    row(category, Some(card.print.card().side), pair(named, balance))
}

pub(super) fn result(result: trace7_live::manual::GameResult, reason: &str) -> Option<Value> {
    use trace7_live::manual::{id, view::win_label};
    let reason = if let Some(key) = win_label(reason) {
        language::msg(key)
    } else {
        // A printed alternate victory uses the localized name of the source.
        let card = id(reason).ok()?;
        trace7_live::manual::view::printed_title(card)
    };
    let side = result.winning_side();
    let headline = match side {
        Some(winner) => language::msg(&format!("{} wins", seat(winner))),
        None => language::msg("Game drawn"),
    };
    Some(row("result", side, pair(headline, reason)))
}
