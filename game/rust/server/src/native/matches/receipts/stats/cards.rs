use super::super::disclosure::StatField;
use super::{Writer, rule};
use serde_json::{Value, json};
use trace7_live::manual::Receipt;
use trace7_live::manual::{
    ModifierChange, Occurrence, Origin, PrintId, Source,
    view::stats::{Card, Contributor, Strength},
};

#[derive(Clone, Copy)]
pub(super) enum Attribution {
    Rule(&'static str),
    Card(Source),
    Template(PrintId),
    Hidden,
    Activation(Origin),
    PaidBoost(Origin, trace7_live::manual::EventId),
    Selection(Source, Option<trace7_live::manual::EventId>),
}

impl From<Contributor> for Attribution {
    fn from(value: Contributor) -> Self {
        match value {
            Contributor::Hidden => Self::Hidden,
            Contributor::Slot(card) => Self::Card(card),
            Contributor::Print(id) => Self::Template(id),
        }
    }
}

fn changed_source(old: Option<Source>, new: Option<Source>) -> Option<Attribution> {
    if old == new {
        return None;
    }
    new.or(old).map(Attribution::Card)
}

impl Writer<'_> {
    pub(super) fn attribute_stat(&self, row: &mut Value, by: Option<Attribution>) {
        row["cause"] = match by {
            Some(Attribution::Rule(key)) => rule(key),
            Some(Attribution::Card(card)) => self.stat_source(row, card),
            Some(Attribution::Template(id)) => json!({"kind":"card","id":id.name()}),
            Some(Attribution::Hidden) => json!({"kind":"hidden"}),
            Some(Attribution::PaidBoost(origin, id)) => {
                let Some(link) = self.report.links.active.get(&Receipt::Event(id)) else {
                    return;
                };
                self.stat_activation(origin, row);
                link.cause(self.g)
            }
            Some(Attribution::Activation(origin)) => self.stat_activation(origin, row),
            Some(Attribution::Selection(card, receipt)) => receipt
                .and_then(|id| self.report.links.active.get(&Receipt::Event(id)))
                .map_or_else(|| self.stat_source(row, card), |link| link.cause(self.g)),
            None => self.stat_rule(),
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
        let amount = |sample: &Strength, source| {
            sample
                .modifiers
                .iter()
                .find(|p| p.same_copy(source))
                .map_or(0, |p| p.amount)
        };
        let mut sources = a
            .modifiers
            .iter()
            .chain(
                b.modifiers
                    .iter()
                    .filter(|p| !a.modifiers.iter().any(|q| q.same_copy(p))),
            )
            .filter(|p| amount(a, p) != amount(b, p));
        if let (Some(part), None) = (sources.next(), sources.next())
            && diff(amount(a, part), amount(b, part))
        {
            return Some(part.contributor().into());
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
            let mut emit = |stat, from: Value, to: Value, by: Option<Attribution>| {
                if let Some(mut row) = self.stat_row(target, stat, from, to) {
                    self.attribute_stat(&mut row, by);
                    out.push(row);
                }
            };
            if old.suppressed_by.is_some() != new.suppressed_by.is_some() {
                emit(
                    StatField::Suppression,
                    u8::from(old.suppressed_by.is_some()).into(),
                    u8::from(new.suppressed_by.is_some()).into(),
                    new.suppressed_by
                        .or(old.suppressed_by)
                        .map(Attribution::Card),
                );
            }
            if let (Some((from, a)), Some((to, b))) = (old.advancement, new.advancement)
                && from != to
            {
                emit(
                    StatField::Advancement,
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
                    StatField::Strength,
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
                emit(StatField::IceTypes, a.labels(), b.labels(), by);
            }
            if let (Some(a), Some(b)) = (&old.rows, &new.rows)
                && a.changed(b)
            {
                let from = a.labels(target.print);
                let to = b.labels(target.print);
                let previous = b.previous_rows(a);
                if from != to || previous.iter().enumerate().any(|(i, old)| *old != Some(i)) {
                    // Applying and lifting a replacement both belong to
                    // the face-up copy that supplied the alternate rows.
                    let cause = changed_source(a.replaced_by, b.replaced_by)
                        .or_else(|| changed_source(old.host_suppressor, new.host_suppressor))
                        .or_else(|| b.changed_grant(a, target.print).map(Attribution::Template))
                        .unwrap_or(Attribution::Card(target));
                    emit(StatField::Subroutines(previous), from, to, Some(cause));
                }
            }
        }
    }
}
