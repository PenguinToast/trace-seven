//! Quote a possible guard from the exposed board and a candidate print.
//! A visible price always wins over an estimate.
use super::*;
use trace7_rules::cards::{Run, rez};

struct Forecast<'a, 'r> {
    run: &'r Route<'a>,
    layer: &'a Seen,
}

impl rez::Context for Forecast<'_, '_> {
    fn advancement(&self) -> i16 {
        self.layer.ice_advancement()
    }
    fn hand(&self) -> usize {
        self.run.left.hq
    }
    fn installed_subtype(&self, subtype: &str) -> i16 {
        self.run
            .actor
            .rig()
            .filter(|p| {
                printed(*p).is_some_and(|c| c.has_subtype(subtype))
                    && !self.run.disappeared.contains(&p.uid.as_str())
            })
            .count() as i16
    }
    fn rezzed_subtype(&self, subtype: &str) -> i16 {
        let board = self
            .run
            .actor
            .view
            .servers
            .iter()
            .flat_map(|s| s.ice.iter().chain(&s.root))
            .filter(|p| p.rezzed && p.ice_has_type(subtype))
            .count();
        let revealed = self
            .run
            .exposed
            .iter()
            .filter(|(_, id)| id.card().has_subtype(subtype))
            .count();
        (board + revealed) as i16
    }
    fn other_unrezzed_ice(&self) -> i16 {
        let facedown = self
            .run
            .actor
            .view
            .servers
            .iter()
            .flat_map(|s| &s.ice)
            .filter(|p| !p.rezzed && p.uid != self.layer.uid)
            .count();
        facedown.saturating_sub(self.run.exposed.len()) as i16
    }
}

impl<'a> Route<'a> {
    pub(super) fn instruction(&self) -> Option<Run> {
        let view = self.actor.view;
        if self.transient {
            return view.run.as_ref()?.instruction;
        }
        let source = self.via?;
        if view.phase == "choice" && view.focus.as_ref().and_then(|p| p.id) == Some(source) {
            return view.pending_run;
        }
        Some(*definition(source)?.play_runs().next()?.run)
    }
    pub(in crate::runner) fn estimate(&self, layer: &'a Seen, id: PrintId) -> Option<i64> {
        self.quoted_rez(layer, id, self.exposed.is_empty())
    }

    pub(in crate::runner) fn later_price(&self, layer: &'a Seen, id: PrintId) -> Option<i64> {
        self.quoted_rez(layer, id, false)
    }

    fn quoted_rez(&self, layer: &'a Seen, id: PrintId, first: bool) -> Option<i64> {
        let board = &self.actor.view.runner.passage;
        if board.outer_ice_block && self.site.ice.last().is_some_and(|p| p.uid == layer.uid) {
            return None;
        }
        if first && let Some(known) = layer.rez_cost {
            return Some(known);
        }
        let printed = id.card().cost?;
        let mut price = i64::from(printed);
        let mut additional = 0;
        if let Some(run) = self.instruction() {
            price += i64::from(run.rez_tax);
            if run.add_printed_rez {
                additional += i64::from(printed);
            }
        }
        if let Some(adjustment) = definition(id).and_then(|d| d.ice?.rez_adjustment) {
            price += i64::from(adjustment(&Forecast { run: self, layer }));
        }
        let budget = rez::Budget {
            first: first && !board.ice_rezzed,
            credits: self.left.corp as i16,
            clicks: self.left.clicks as i16,
        };
        for adjustment in &board.ice_modifiers {
            if adjustment
                .server
                .as_ref()
                .is_some_and(|s| s != &self.site.id)
                || self.disappeared.contains(&adjustment.source.as_str())
            {
                continue;
            }
            match adjustment.term.amount(
                budget,
                |t| id.card().has_subtype(t),
                || horizon::possible_layer(layer, id, &self.site.id).subs.len(),
            ) {
                Some(rez::Change::Price(n)) => price += i64::from(n),
                Some(rez::Change::Additional(n)) => additional += i64::from(n),
                None => (),
            }
        }
        for card in self.site.root.iter().filter(|p| p.rezzed && !p.suppressed) {
            for m in rules(card).into_iter().flat_map(|d| d.modifiers) {
                if let Modifier::IceRezDiscountHere(n) = *m {
                    price -= i64::from(n);
                }
            }
        }
        Some(price.max(0) + additional)
    }
}
