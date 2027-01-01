//! A copied instruction opens another mandatory picker. There may be no
//! decline, and a narrow copy can be the only route out of a cycle.
use super::*;
use std::collections::BTreeMap;
use trace7_rules::observation::{PickPurpose, RowAction};

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub(super) struct Chain {
    board: u64,
    steps: u32,
    uses: BTreeMap<u64, u32>,
}

pub(super) struct Menu<'a> {
    view: &'a Observation,
    targets: bool,
}

impl<'a> Menu<'a> {
    pub(super) fn new(view: &'a Observation) -> Option<Self> {
        let first = view.offers.first()?;
        let targets = first.pick_purpose == Some(PickPurpose::CopySub);
        if !view.side.is_corp()
            || view.ordering
            || !view.offers.iter().all(|a| {
                !a.early_answer
                    && if targets {
                        a.pick_purpose == Some(PickPurpose::CopySub)
                    } else {
                        a.sub_operation.is_some_and(RowAction::fires)
                    }
            })
        {
            return None;
        }
        Some(Self { view, targets })
    }

    // Picking an ice changes the focus, and firing a copy changes it again.
    // None of that is progress. A changed row, balance or board is.
    fn position(&self) -> u64 {
        let v = self.view;
        let mut h = DefaultHasher::new();
        (
            v.turn,
            v.active.is_corp(),
            &v.corp,
            &v.runner,
            &v.access_server,
            v.access_index,
            v.access_total,
        )
            .hash(&mut h);
        if let Some(origin) = v.access_origin {
            origin.hash(&mut h);
        }
        if let Some(r) = &v.run {
            (&r.server, r.position, &r.ice, r.credits, &r.source_handle).hash(&mut h);
        }
        board(v, None, &mut Vec::new(), &mut h);
        h.finish()
    }

    fn continues(&self, a: &Offer) -> bool {
        if !self.targets {
            return a.row.effect.copy_sub;
        }
        self.view
            .servers
            .iter()
            .flat_map(|s| &s.ice)
            .find(|p| p.rezzed && a.card.as_ref() == Some(&p.uid))
            .is_none_or(|p| p.subs.iter().all(|r| r.effect.copy_sub))
    }

    fn edge(&self, a: &Offer) -> u64 {
        let mut h = DefaultHasher::new();
        (
            self.targets,
            self.view.focus.as_ref().map(|p| &p.uid),
            &a.card,
            a.sub_index,
            &a.row,
        )
            .hash(&mut h);
        h.finish()
    }

    pub(super) fn record(&self, saved: &mut Option<Chain>, a: &Offer) {
        if !self.targets && !self.continues(a) {
            *saved = None;
            return;
        }
        let board = self.position();
        let chain = saved.get_or_insert_with(Chain::default);
        if chain.board != board {
            *chain = Chain {
                board,
                ..Default::default()
            };
        }
        chain.steps = chain.steps.saturating_add(1);
        let uses = chain.uses.entry(self.edge(a)).or_default();
        *uses = uses.saturating_add(1);
    }

    /// Two complete copy choices can go through unchanged. After that,
    /// take a visible exit. Where every offered instruction copies again,
    /// rotate through the least-used edges, including restricted copies.
    /// This explores reachable exits even when menus change order.
    pub(super) fn allowed(&self, saved: Option<&Chain>) -> Option<Vec<bool>> {
        let chain = saved.filter(|c| c.steps >= 4 && c.board == self.position())?;
        let menu = &self.view.offers;
        let mut allow: Vec<_> = menu.iter().map(|a| !self.continues(a)).collect();
        if !allow.contains(&true) {
            let count = |a: &Offer| chain.uses.get(&self.edge(a)).copied().unwrap_or(0);
            let min = menu.iter().map(count).min()?;
            for (slot, action) in allow.iter_mut().zip(menu) {
                *slot = count(action) == min;
            }
        }
        Some(allow)
    }
}
