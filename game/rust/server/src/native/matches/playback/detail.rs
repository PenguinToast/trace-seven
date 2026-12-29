//! Typed detail for a verified move. Resolve physical cards and rows in the
//! pre-move state. Only playback converts row identities to printed positions.
//! A selected price describes intent. Interruptions can change the payment.
mod ordinary;
#[cfg(test)]
mod tests;
use super::super::plan::Selected;
use super::CardRef;
use serde::Serialize;
use serde_json::{Value, json};
use trace7_live::manual::breaker;
use trace7_live::manual::{
    Action, CardPayment, ManualMatch, RunChoice,
    view::{counter_message, printed_title},
};

#[derive(Clone, Serialize)]
#[serde(
    tag = "kind",
    rename_all = "kebab-case",
    rename_all_fields = "camelCase"
)]
pub(in super::super) enum Detail {
    #[serde(skip)]
    Ordinary {
        intent: ordinary::Intent,
        kind: &'static str,
        message: Value,
    },
    Choice(super::choice::Choice),
    Install {
        card: CardRef,
        server: String,
        #[serde(skip_serializing_if = "Option::is_none")]
        credits: Option<i16>,
        #[serde(skip_serializing_if = "Vec::is_empty")]
        removed: Vec<Removal>,
    },
    Discard {
        targets: Vec<CardRef>,
        end_turn: bool,
    },
    CounterPump {
        source: CardRef,
        counter: &'static str,
        strength_gain: i16,
    },
    Break {
        breaker: CardRef,
        ice: CardRef,
        subroutines: Vec<usize>,
        credits: i16,
        #[serde(skip_serializing_if = "Option::is_none")]
        clicks: Option<u8>,
        #[serde(skip_serializing_if = "Option::is_none")]
        counter_boost: Option<Counters>,
        #[serde(skip_serializing_if = "Option::is_none")]
        break_counter: Option<Counters>,
        // Explicit null means this quote does not consume a card. Only
        // recordings predating structured card costs omit the field.
        card_payment: Option<CardPayment>,
    },
}

/// The actor's caption names the old slot. Playback identities and
/// authorization always refer to the selected physical card.
#[derive(Clone, Serialize)]
pub(in super::super) struct Removal {
    #[serde(flatten)]
    card: CardRef,
    #[serde(skip)]
    number: usize,
}

#[derive(Clone, Serialize)]
pub(in super::super) struct Counters {
    #[serde(rename = "type")]
    kind: &'static str,
    count: usize,
}

fn join(parts: impl IntoIterator<Item = Value>, separator: &str) -> Value {
    let mut fields = json!({"separator":separator});
    for (i, part) in parts.into_iter().enumerate() {
        fields[i.to_string()] = part;
    }
    json!({"key":"@join","args":fields})
}

impl Detail {
    pub(in super::super) fn capture<'a>(
        before: &ManualMatch,
        selected: &Selected,
        prior: impl FnOnce() -> std::borrow::Cow<'a, Value>,
    ) -> Option<Self> {
        let g = before.trusted_game();
        let card = |uid: u32| {
            let p = g.piece(uid)?;
            Some(CardRef {
                id: p.id,
                uid: Some(g.handle(p)),
                face: None,
            })
        };
        if let Some(ids) = selected.discards() {
            let hand = &g.player(g.side).hand;
            let targets = ids
                .iter()
                .map(|id| {
                    let chosen = hand.iter().find(|p| g.handle(p) == *id)?;
                    card(chosen.uid)
                })
                .collect::<Option<_>>()?;
            return Some(Self::Discard {
                targets,
                end_turn: matches!(selected.action, Action::EndTurn),
            });
        }
        if let Some(ids) = selected.replacements()
            && let Some((uid, server, cost)) = before.server_install(&selected.action)
        {
            let row = g.installation_row(uid, server)?;
            let removed = before
                .server_removals(uid, server, ids)
                .ok()?
                .into_iter()
                .map(|removed| {
                    Some(Removal {
                        card: card(removed)?,
                        number: row.iter().position(|p| p.uid == removed)? + 1,
                    })
                })
                .collect::<Option<Vec<_>>>()?;
            let incoming = g.piece(uid)?;
            let selected = if incoming.id.card().kind == trace7_live::manual::Kind::Ice {
                g.ice_price_after(server, cost, removed.len())?
            } else {
                cost
            };
            return Some(Self::Install {
                card: card(uid)?,
                server: server.to_owned(),
                credits: g.install_charge(incoming, selected),
                removed,
            });
        }
        if let Some(choice) = super::choice::Choice::capture(g, &selected.action, prior) {
            return Some(Self::Choice(choice));
        }
        let encounter = g.run.as_ref()?.displayed_encounter();
        let ice = encounter.ice?;
        let handles = selected.break_rows();
        let pump = |uid| breaker(g, g.piece(uid)?.id)?.pump.counter();
        if let Action::Encounter(RunChoice::Pump { uid, amount, .. }) = selected.action
            && handles.is_none()
        {
            return Some(Self::CounterPump {
                source: card(uid)?,
                counter: pump(uid)?,
                strength_gain: amount,
            });
        }
        let terms = g.action_terms(&selected.action);
        let (source, subroutines, payment) = if let Some(handles) = handles {
            let quote = terms.breaks?;
            if quote.ice != Some(ice) {
                return None;
            }
            let subs = before
                .break_rows(handles)?
                .into_iter()
                .map(|id| encounter.row_index(id))
                .collect::<Option<Vec<_>>>()?;
            let payment = quote.cost(&subs)?;
            (quote.source, subs, payment)
        } else {
            let full = terms.full_break?;
            if full.ice != ice {
                return None;
            }
            let subs = full
                .rows
                .iter()
                .map(|&id| encounter.row_index(id))
                .collect::<Option<Vec<_>>>()?;
            (full.source, subs, full.cost)
        };
        let counters = |(kind, count)| Counters { kind, count };
        Some(Self::Break {
            breaker: card(source)?,
            ice: card(ice)?,
            subroutines,
            credits: payment.credits,
            clicks: if selected.action == Action::Answer(true) {
                None
            } else {
                Some(u8::try_from(payment.clicks).ok()?)
            },
            counter_boost: payment.counter_boost.map(counters),
            break_counter: payment.break_counter.map(counters),
            card_payment: payment.card,
        })
    }

    pub(in super::super) fn ordinary(
        g: &trace7_live::manual::Game,
        actor: trace7_live::manual::Side,
        selected: &Selected,
        kind: &'static str,
        message: &Value,
    ) -> Option<Self> {
        Some(Self::Ordinary {
            intent: ordinary::Intent::capture(g, actor, selected)?,
            kind,
            message: message.clone(),
        })
    }

    pub(in super::super) fn kind(&self) -> &'static str {
        match self {
            Self::Ordinary { kind, .. } => kind,
            Self::Choice(_) => "choice",
            Self::Install { .. } => "install",
            Self::Discard { .. } => "discard",
            Self::Break { .. } | Self::CounterPump { .. } => "ability",
        }
    }

    pub(in super::super) fn movement(&self, actor: &str) -> Value {
        let mut v = match self {
            Self::Ordinary { intent, .. } => json!(intent),
            _ => json!(self),
        };
        v["actor"] = actor.into();
        v
    }

    pub(in super::super) fn message(&self) -> Value {
        match self {
            Self::Ordinary { message, .. } => message.clone(),
            Self::Choice(choice) => choice.message(),
            Self::Discard { targets, end_turn } => {
                let titles = join(targets.iter().map(|p| printed_title(p.id)), ", ");
                let discard = json!({"key":"Discard {0}","args":{"0":titles}});
                if *end_turn {
                    join([json!({"key":"End turn"}), discard], " · ")
                } else {
                    discard
                }
            }

            Self::Install {
                card,
                server,
                removed,
                credits,
            } => {
                let mut parts = vec![
                    json!({"key":"Install {0}", "args":{"0":printed_title(card.id)}}),
                    trace7_live::manual::view::server_message(server),
                ];
                if removed.is_empty() {
                    let label = if card.id.card().kind == trace7_live::manual::Kind::Ice {
                        "Keep all ice"
                    } else {
                        "Keep all root cards"
                    };
                    parts.push(json!({"key":label}));
                } else {
                    let mut ordered = removed.iter().collect::<Vec<_>>();
                    ordered.sort_unstable_by_key(|p| p.number);
                    let titles = join(ordered.into_iter().map(|p| json!({"key":"#{0} {1}","args":{"0":p.number,"1":printed_title(p.card.id)}})), ", ");
                    parts.push(json!({"key":"Trash {0}","args":{"0":titles}}));
                }
                if let Some(credits) = credits {
                    parts.push(json!({"key":"{0}₡","args":{"0":credits}}));
                }
                join(parts, " · ")
            }
            Self::CounterPump {
                source,
                counter,
                strength_gain,
            } => join(
                [
                    printed_title(source.id),
                    json!({"key":"Spend {credits} for {change} strength","args":{
                        "credits":counter_message(1, counter),
                        "change":format!("+{strength_gain}")
                    }}),
                ],
                " · ",
            ),
            Self::Break {
                breaker,
                ice,
                subroutines,
                credits,
                counter_boost,
                break_counter,
                clicks,
                card_payment,
                ..
            } => {
                let rows = join(
                    subroutines
                        .iter()
                        .map(|i| json!({"key":"#{0}","args":{"0":i+1}})),
                    ", ",
                );
                let mut parts = vec![
                    printed_title(breaker.id),
                    printed_title(ice.id),
                    json!({"key":"Break {0}", "args":{"0":rows}}),
                ];
                if *credits > 0
                    || (break_counter.is_none()
                        && counter_boost.is_none()
                        && card_payment.is_none()
                        && clicks.unwrap_or(0) == 0)
                {
                    parts.push(json!({"key":"{0}₡", "args":{"0":credits}}));
                }
                if let Some(n) = clicks.filter(|&n| n != 0) {
                    let key = if n == 1 { "{n} click" } else { "{n} clicks" };
                    parts.push(json!({"key":key,"args":{"n":n}}));
                }
                for c in [break_counter, counter_boost].into_iter().flatten() {
                    parts.push(counter_message(c.count, c.kind));
                }
                if let Some(card) = card_payment {
                    parts.push(match card {
                        CardPayment::TrashSelf => json!({"key":"Trash"}),
                        CardPayment::TrashGrip(1) => json!({"key":"Trash a card from the grip"}),
                        CardPayment::TrashGrip(n) => {
                            json!({"key":"Trash {0} cards from your grip","args":{"0":n}})
                        }
                        CardPayment::FlipHostedCopy => json!({"key":"flip one copy"}),
                    });
                }
                join(parts, " · ")
            }
        }
    }
}
