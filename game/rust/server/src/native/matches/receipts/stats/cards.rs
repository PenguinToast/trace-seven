use super::{Writer, rule};
use serde_json::{Value, json};
use trace7_live::manual::Receipt;
use trace7_live::manual::{
    ModifierChange, Occurrence, Origin, Source,
    view::stats::{Card, Strength},
};

#[derive(Clone, Copy)]
enum Attribution {
    Rule(&'static str),
    Card(Source),
    Activation(Origin),
    PaidBoost(Origin, trace7_live::manual::EventId),
    Selection(Source, Option<trace7_live::manual::EventId>),
}

fn changed_source(old: Option<Source>, new: Option<Source>) -> Option<Attribution> {
    if old == new {
        return None;
    }
    new.or(old).map(Attribution::Card)
}

impl Writer<'_> {
    fn stat_source(&self, source: Source) -> Value {
        let mut cause =
            json!({"kind":"card","id":source.print.name(),"uid":self.g.journal_handle(source)});
        if let Some(link) = self.events.journal.iter().find_map(|e| {
            matches!(e.fact,Occurrence::Played{card,..} if card==source)
                .then(|| self.report.links.active.get(&Receipt::Event(e.id)))
                .flatten()
        }) {
            cause["playEvent"] = link.reference(self.g);
        }
        cause
    }

    fn attribute_card_stat(&self, row: &mut Value, by: Option<Attribution>) {
        row["cause"] = match by {
            Some(Attribution::Rule(key)) => rule(key),
            Some(Attribution::Card(card)) => self.stat_source(card),
            Some(Attribution::PaidBoost(origin, id)) => {
                let Some(card) = origin.cause.source() else {
                    return;
                };
                let Some(link) = self.report.links.active.get(&Receipt::Event(id)) else {
                    return;
                };
                if let Some(action) =
                    super::super::outcome::action(self.g, origin, &self.g.journal_handle(card))
                {
                    row["action"] = action;
                }
                link.cause(self.g)
            }
            Some(Attribution::Activation(origin)) => {
                let Some(card) = origin.cause.source() else {
                    return;
                };
                let uid = self.g.journal_handle(card);
                if let Some(action) = super::super::outcome::action(self.g, origin, &uid) {
                    row["action"] = action;
                }
                self.stat_source(card)
            }
            Some(Attribution::Selection(card, receipt)) => receipt
                .and_then(|id| self.report.links.active.get(&Receipt::Event(id)))
                .map_or_else(|| self.stat_source(card), |link| link.cause(self.g)),
            None => rule(self.command),
        };
    }

    /// Never infer an activation from the changed total. A matching
    /// contribution must account for the entire difference on the target.
    fn strength_change(
        &self,
        old: &Card,
        new: &Card,
        a: &Strength,
        b: &Strength,
    ) -> Option<Attribution> {
        let delta = i32::from(b.total) - i32::from(a.total);
        let diff = |before: i16, after: i16| i32::from(after) - i32::from(before) == delta;
        if let Some(activation)=self.events.journal.iter().find_map(|e|{
            if matches!(e.fact,Occurrence::Boost{source,from,to,..} if source==new.card && a.total==from && b.total==to)
                && let Some(id)=e.parent
                && self.report.links.active.contains_key(&Receipt::Event(id)) {
                return Some(Attribution::PaidBoost(e.origin,id))
            }
            None
        }){
            return Some(activation)
        }
        if diff(a.intrinsic, b.intrinsic) {
            return changed_source(old.host_suppressor, new.host_suppressor)
                .or(Some(Attribution::Card(new.card)));
        }
        if diff(a.turn, b.turn) {
            return Some(Attribution::Rule("turn"));
        }
        if diff(a.encounter, b.encounter) {
            for change in self.events.modifiers {
                if let ModifierChange::Weaken {
                    target,
                    origin,
                    amount,
                } = *change
                    && target == new.card
                    && -i32::from(amount) == delta
                {
                    return Some(Attribution::Activation(origin));
                }
            }
            return Some(Attribution::Rule("encounter"));
        }
        if diff(a.run, b.run) {
            for (previous, current, sign) in [(a, b, 1_i32), (b, a, -1)] {
                if let Some(&(origin, n)) = current
                    .lasting
                    .strip_prefix(previous.lasting.as_slice())
                    .and_then(|v| if v.len() == 1 { v.first() } else { None })
                    && sign * i32::from(n) == delta
                {
                    return Some(Attribution::Activation(origin));
                }
            }
            return Some(Attribution::Rule("run"));
        }
        None
    }

    pub(super) fn card_stats(&self, out: &mut Vec<Value>, before: &[Card], after: &[Card]) {
        for (i, new) in after.iter().enumerate() {
            // Most cards did not move. Fall back to the exact physical
            // handle when an install or removal shifted the board.
            let Some(old) = before
                .get(i)
                .filter(|c| c.card == new.card)
                .or_else(|| before.iter().find(|c| c.card == new.card))
            else {
                continue;
            };
            let target = new.card;
            let side = target.print.card().side;
            let mut emit = |stat: &str, from: Value, to: Value, by: Option<Attribution>| {
                let mut row = json!({"stat":stat,"side":side,"uid":self.g.journal_handle(target),"from":from,"to":to});
                self.attribute_card_stat(&mut row, by);
                out.push(row);
            };
            if old.suppressed_by.is_some() != new.suppressed_by.is_some() {
                emit(
                    "suppression",
                    u8::from(old.suppressed_by.is_some()).into(),
                    u8::from(new.suppressed_by.is_some()).into(),
                    new.suppressed_by
                        .or(old.suppressed_by)
                        .map(Attribution::Card),
                );
            }
            // A rez may make the target public, but it cannot disclose
            // the pre-rez value. The same applies in reverse on a derez.
            if self.seat != side && !(old.public && new.public) {
                continue;
            }
            if let (Some((from, a)), Some((to, b))) = (old.advancement, new.advancement)
                && from != to
            {
                emit(
                    "advancement",
                    from.into(),
                    to.into(),
                    (i32::from(to) - i32::from(from) == i32::from(b) - i32::from(a))
                        .then_some(Attribution::Card(target)),
                );
            }
            if let (Some(a), Some(b)) = (&old.strength, &new.strength)
                && a.total != b.total
            {
                emit(
                    "strength",
                    a.total.into(),
                    b.total.into(),
                    self.strength_change(old, new, a, b),
                );
            }
            if let (Some(a), Some(b)) = (old.types, new.types)
                && a != b
            {
                let by = self.events.modifiers.iter().find_map(|c| match *c {
                    ModifierChange::AddType {
                        target: t,
                        source,
                        receipt,
                        ..
                    } if t == target => Some(Attribution::Selection(source, receipt)),
                    _ => None,
                });
                emit("iceTypes", a.labels(), b.labels(), by);
            }
            if let (Some(a), Some(b)) = (&old.rows, &new.rows)
                && a.changed(b)
            {
                let from = a.labels(target.print);
                let to = b.labels(target.print);
                if from != to {
                    // Applying and lifting a replacement both belong to
                    // the face-up copy that supplied the alternate rows.
                    let cause = changed_source(a.replaced_by, b.replaced_by)
                        .or_else(|| changed_source(old.host_suppressor, new.host_suppressor))
                        .unwrap_or(Attribution::Card(target));
                    emit("subroutines", from, to, Some(cause));
                }
            }
        }
    }
}
