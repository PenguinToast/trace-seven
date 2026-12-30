//! Audit paid Corp operations from the original decisions in a paired game.
//! The audit never modifies the game or supplies policy inputs.
use serde::Serialize;
use serde_json::{Value, json};
use std::collections::BTreeMap;
use trace7_rules::observation::OfferKind;
use trace7_rules::{
    Action, DecisionPoint, Effect, Game, Kind,
    cards::{CorpEffect, Selection, definition},
    observation::Observation,
};

/// The only printed effect either selects an installed card or asks for a
/// trace with only that selection on success. The engine runs exactly the
/// same target filter at the stated zero margin. Dynamic margins are excluded.
fn empty_target(g: &Game, action: &Action) -> Option<&'static str> {
    let Action::Play { uid, .. } = action else {
        return None;
    };
    let p = g.piece(*uid)?;
    let d = definition(p.id)?;
    let only = |effects: &[Effect]| {
        matches!(
            effects,
            [Effect::Corp(CorpEffect::SelectCards(
                Selection::Installed { margin: 0 }
            ))]
        )
    };
    let kind = if only(d.play) {
        "direct_target"
    } else if matches!(d.play, [Effect::Trace(_)]) {
        let t = d.trace?;
        if !only(t.success)
            || !t.failure.is_empty()
            || t.ice_success.is_some()
            || t.on_success.is_some()
            || t.margin_trash
            || t.repeat_at.is_some()
        {
            return None;
        }
        "trace_target"
    } else {
        return None;
    };
    use trace7_rules::corp_extra::selection::{has_target, target};
    target(g, *uid)?;
    (!has_target(g, p)).then_some(kind)
}

fn offer(v: &Observation, i: usize) -> Value {
    let o = &v.offers[i];
    json!([
        i,
        o.kind,
        o.id,
        o.server,
        o.mode,
        o.amount,
        o.answer,
        o.click_cost,
        o.credit_cost,
        o.card
    ])
}

struct Pending {
    before: Observation,
    step: u32,
    slot: usize,
    empty: Option<&'static str>,
    decisions: Vec<Value>,
}

#[derive(Serialize, Default)]
pub struct Audit {
    #[serde(skip)]
    pending: Option<Pending>,
    played: BTreeMap<&'static str, u32>,
    empty_offers: BTreeMap<&'static str, u32>,
    empty_plays: BTreeMap<&'static str, u32>,
    unresolved: u32,
    hits: Vec<Value>,
}
impl Pending {
    fn resolve(self, v: &Observation, report: &mut Audit) {
        let pre = &self.before;
        let card = &pre.offers[self.slot];
        let c = &pre.corp;
        let r = &pre.runner;
        let corp_debit = c.credits - v.corp.credits;
        // Operation consumes its click(s) and leaves HQ. Any immediate income
        // over mere reimbursement, runner pressure, point, or visible board
        // change disqualifies an observational flag.
        let unchanged = v.corp.hand_size + 1 == c.hand_size
            && c.clicks - v.corp.clicks >= card.click_cost.max(1)
            && v.corp.points == c.points
            && v.corp.scored == c.scored
            && v.corp.bad_pub == c.bad_pub
            && v.corp.active_current == c.active_current
            && v.corp.active_identity == c.active_identity
            && v.corp.deck == c.deck
            && v.corp.discard.len() == c.discard.len() + 1
            && v.servers == pre.servers
            && v.rig == pre.rig
            && v.runner == *r
            && corp_debit >= 0;
        if self.empty.is_none() && !unchanged {
            return;
        }
        report.hits.push(json!({
          "finding":self.empty.unwrap_or("flat_snapshot"),
          "flat":unchanged, "turn":pre.turn, "step":self.step,
          "card":card.id,"cost":corp_debit,"runner_debit":r.credits-v.runner.credits,
          "score":[c.points,r.points],"corp_clicks":c.clicks, "cash":[c.credits,r.credits],
          "grip":r.hand_size,"rd":c.deck, "hq":c.hand_size,"tags":r.tags,
          "rig":pre.rig.iter().map(|p|p.id).collect::<Vec<_>>(),
          "index":self.slot,"offers":(0..pre.offers.len()).map(|i|offer(pre,i)).collect::<Vec<_>>(),
          "follow":self.decisions,
        }))
    }
}

impl Audit {
    pub fn record(&mut self, point: &DecisionPoint, v: Observation, step: u32, index: usize) {
        let side = v.side as usize;
        let acting = side == 0 && v.phase == "action" && v.active == v.side;
        if let Some(active) = self.pending.as_mut() {
            if v.turn != active.before.turn || v.active as usize != 0 {
                self.pending = None;
            } else if acting {
                self.pending.take().unwrap().resolve(&v, self);
                self.unresolved -= 1;
            } else {
                active
                    .decisions
                    .push(json!([side, v.phase, offer(&v, index)]));
            }
        }
        if acting {
            let mut selected = None;
            for (k, o) in v.offers.iter().enumerate() {
                if o.kind != OfferKind::Play || o.click_cost <= 0 {
                    continue;
                }
                let Some(id) = o.id.filter(|p| p.card().kind == Kind::Operation) else {
                    continue;
                };
                let empty = empty_target(point.game(), &point.menu()[k]);
                if empty.is_some() {
                    *self.empty_offers.entry(id.name()).or_default() += 1;
                }
                if k == index {
                    *self.played.entry(id.name()).or_default() += 1;
                    if empty.is_some() {
                        *self.empty_plays.entry(id.name()).or_default() += 1;
                    }
                    selected = Some(empty);
                }
            }
            if let Some(empty) = selected {
                self.unresolved += 1;
                self.pending = Some(Pending {
                    before: v,
                    step,
                    slot: index,
                    empty,
                    decisions: Vec::new(),
                });
            }
        }
    }
}
