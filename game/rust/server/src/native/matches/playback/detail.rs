//! Typed detail for a verified move. Resolve physical cards and rows in the
//! pre-move state. Only playback converts row identities to printed positions.
//! A selected price describes intent. Interruptions can change the payment.
#[cfg(test)]
mod tests;
use super::super::plan::Selected;
use super::CardRef;
use serde::Serialize;
use serde_json::{Value, json};
use trace7_live::manual::{
    Action, ManualMatch, RunChoice,
    view::{counter_message, printed_title},
};
use trace7_live::manual::{break_plan, breaker};

#[derive(Clone, Serialize)]
#[serde(
    tag = "kind",
    rename_all = "kebab-case",
    rename_all_fields = "camelCase"
)]
pub(in super::super) enum Detail {
    Choice(super::choice::Choice),
    Install {
        card: CardRef,
        server: String,
        credits: i16,
        #[serde(skip_serializing_if = "Vec::is_empty")]
        removed: Vec<CardRef>,
    },
    CounterPump {
        source: CardRef,
        counter: &'static str,
        #[serde(skip)]
        amount: i16,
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
    },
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
        if let Some(ids) = selected.replacements()
            && let Some((uid, server, cost)) = before.server_install(&selected.action)
        {
            let removed = before
                .server_removals(uid, server, ids)
                .ok()?
                .into_iter()
                .map(card)
                .collect::<Option<Vec<_>>>()?;
            let credits = if g.piece(uid)?.id.card().kind == trace7_live::manual::Kind::Ice {
                g.ice_price_after(server, cost, removed.len())?
            } else {
                cost
            };
            return Some(Self::Install {
                card: card(uid)?,
                server: server.to_owned(),
                credits,
                removed,
            });
        }
        if let Some(choice) = super::choice::Choice::capture(g, &selected.action, prior) {
            return Some(Self::Choice(choice));
        }
        let encounter = g.run.as_ref()?.displayed();
        let ice = encounter.ice?;
        let handles = selected.break_rows();
        let pump = |uid| breaker(g, g.piece(uid)?.id)?.pump.counter();
        let source = match selected.action {
            Action::Encounter(RunChoice::Pump { uid, amount, .. }) if handles.is_none() => {
                return Some(Self::CounterPump {
                    source: card(uid)?,
                    counter: pump(uid)?,
                    amount,
                });
            }
            Action::Encounter(RunChoice::FullBreak { uid, .. }) => uid,
            Action::Encounter(RunChoice::Pump { uid, .. } | RunChoice::Break { uid, .. })
            | Action::Ability { uid, .. }
                if handles.is_some() =>
            {
                uid
            }
            Action::Answer(true) if handles.is_some() => g.offered_break()?.source,
            _ => return None,
        };
        let subroutines: Vec<usize> = if let Some(handles) = handles {
            before
                .break_rows(handles)?
                .into_iter()
                .map(|id| encounter.row_index(id))
                .collect::<Option<_>>()?
        } else {
            encounter
                .subs
                .iter()
                .enumerate()
                .filter_map(|(i, s)| (!s.broken && !s.fired).then_some(i))
                .collect()
        };
        if subroutines.is_empty() {
            return None;
        }
        let breaker = card(source)?;
        let ice = card(ice)?;
        if selected.action == Action::Answer(true) {
            return Some(Self::Break {
                breaker,
                ice,
                subroutines,
                credits: g.offered_break()?.price,
                clicks: None,
                counter_boost: None,
                break_counter: None,
            });
        }
        let plan = break_plan(g, source)?;
        let batches = subroutines
            .len()
            .checked_sub(1)?
            .checked_div(usize::from(plan.per))?
            + 1;
        let credits = plan
            .price
            .checked_mul(i16::try_from(batches).ok()?)?
            .checked_add(plan.boost)?;
        let counter_boost = pump(source)
            .filter(|_| plan.times > 0)
            .map(|kind| Counters {
                kind,
                count: plan.times as usize,
            });
        let break_counter = plan.payment.counter().map(|(kind, n)| Counters {
            kind,
            count: batches * usize::from(n),
        });
        Some(Self::Break {
            breaker,
            ice,
            subroutines,
            credits,
            clicks: Some(0),
            counter_boost,
            break_counter,
        })
    }

    pub(in super::super) fn kind(&self) -> &'static str {
        match self {
            Self::Choice(_) => "choice",
            Self::Install { .. } => "install",
            Self::Break { .. } | Self::CounterPump { .. } => "ability",
        }
    }

    pub(super) fn movement(&self, actor: &str) -> Value {
        let mut v = json!(self);
        v["actor"] = actor.into();
        v
    }

    pub(in super::super) fn message(&self) -> Value {
        match self {
            Self::Choice(choice) => choice.message(),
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
                if !removed.is_empty() {
                    let titles = join(removed.iter().map(|p| printed_title(p.id)), ", ");
                    parts.push(json!({"key":"Trash {0}","args":{"0":titles}}));
                }
                parts.push(json!({"key":"{0}₡","args":{"0":credits}}));
                join(parts, " · ")
            }
            Self::CounterPump {
                source,
                counter,
                amount,
            } => join(
                [
                    printed_title(source.id),
                    json!({"key":"Spend {credits} for {change} strength","args":{
                        "credits":counter_message(1, counter),
                        "change":format!("+{amount}")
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
                if *credits > 0 || break_counter.is_none() {
                    parts.push(json!({"key":"{0}₡", "args":{"0":credits}}));
                }
                for c in [break_counter, counter_boost].into_iter().flatten() {
                    parts.push(counter_message(c.count, c.kind));
                }
                join(parts, " · ")
            }
        }
    }
}
