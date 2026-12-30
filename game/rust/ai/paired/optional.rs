//! Explicit optional menus. Never serialize a target, handle, dynamic mode
//! or the private alternatives of a search or install.
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};
use trace7_rules::observation::{OfferKind, PickPurpose};
use trace7_rules::{
    Game, PrintId,
    cards::Effect,
    observation::{Interaction, Observation, Offer},
};

#[derive(Default, Serialize)]
pub(super) struct Counts {
    declined: usize,
    chosen: usize,
    first_decline: Option<u32>,
    first_choice: Option<u32>,
}

pub(super) fn source(g: &Game, v: &Observation) -> Option<PrintId> {
    if let Some(prompt) = g.prompt {
        return Some(g.public_piece(prompt.source)?.id);
    }
    // Specialized prompts can lack an effect origin. Link the observed
    // focus only to that exact, publicly visible physical copy.
    let focus = v.focus.as_ref()?;
    let id = focus.id?;
    let piles = [&g.corp, &g.runner].into_iter().flat_map(|p| {
        std::iter::once(&p.identity)
            .chain(&p.scored)
            .chain(&p.discard)
            .chain(&p.resolving)
    });
    let p = g
        .installed()
        .chain(&g.hosted)
        .chain(piles)
        .find(|p| p.id == id && g.handle(p) == focus.uid)?;
    Some(g.public_piece(p.uid)?.id)
}

fn declines(a: &Offer) -> bool {
    if let Some(Interaction::CommitSelection { selected }) = a.interaction {
        return selected == 0;
    }
    matches!(a.mode.as_deref(), Some("decline" | "skip"))
        || a.answer == Some(false) && a.mode.is_none()
}

fn terms(a: &Offer) -> String {
    let mut key = a.kind.to_string();
    if let Some(purpose) = a.pick_purpose.map(PickPurpose::key) {
        key.push_str(&format!(" {purpose}"));
    }
    // Card-specific prices and quoted target lists could identify a held
    // card. Keep the kind of pick, never the options or their number.
    if a.card_pick || (a.card.is_some() || a.id.is_some()) && a.answer.is_none() {
        return key;
    }
    if let Some(question) = a.question {
        // Instructions can carry a private instance ID. Only report
        // scalar outcomes whose payload cannot describe a target.
        match question {
            trace7_rules::cards::TurnQuestion::Instruction(
                Effect::Gain(_) | Effect::Draw(_) | Effect::Take(_) | Effect::Damage(..),
            ) => key.push_str(&format!(" {question:?}")),
            trace7_rules::cards::TurnQuestion::Instruction(_) => key.push_str(" instruction"),
            _ => key.push_str(&format!(" {question:?}")),
        }
    }
    if let Some(
        i @ (Interaction::GainCredits(_)
        | Interaction::Draw(_)
        | Interaction::OptionalDraw(_)
        | Interaction::OptionalSabotage(_)
        | Interaction::AddCounters(_)
        | Interaction::PlaceAdvancement(_)
        | Interaction::Bypass
        | Interaction::AccessCount
        | Interaction::AccessFee
        | Interaction::ThreatPurchase(_)),
    ) = &a.interaction
    {
        key.push_str(&format!(" {i:?}"));
    }
    if let Some(amount) = a.amount {
        key.push_str(&format!(" amount={amount}"));
    }
    key.push_str(&format!(
        " credits={} clicks={}",
        a.credit_cost, a.click_cost
    ));
    key
}

pub(super) fn record(
    counts: &mut BTreeMap<String, Counts>,
    g: &Game,
    v: &Observation,
    index: usize,
    step: u32,
) -> Option<String> {
    if !v.offers.iter().any(declines)
        || v.offers.iter().any(|o| {
            o.toll.is_some()
                || o.kind == OfferKind::Continue
                || o.unselect
                || matches!(o.interaction, Some(Interaction::Alternatives { .. }))
        })
    {
        return None;
    }
    let id = source(g, v)?;
    let take: BTreeSet<_> = v
        .offers
        .iter()
        .filter(|a| !declines(a))
        .map(terms)
        .collect();
    if take.is_empty() {
        return None;
    }
    let side = if v.side.is_corp() { "corp" } else { "runner" };
    let origin = match g.prompt {
        Some(p) => match (p.event, p.effect) {
            (Some(event), _) | (_, Effect::Resolve(event)) => format!("{event:?}"),
            _ => "prompt".into(),
        },
        None => "focus".into(),
    };
    let key = format!(
        "{side} {} {} {origin} {}",
        v.phase,
        id.name(),
        take.into_iter().collect::<Vec<_>>().join(" / ")
    );
    let count = counts.entry(key.clone()).or_default();
    if declines(&v.offers[index]) {
        count.declined += 1;
        count.first_decline.get_or_insert(step);
    } else {
        count.chosen += 1;
        count.first_choice.get_or_insert(step);
    }
    Some(key)
}
