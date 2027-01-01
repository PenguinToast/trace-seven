//! Challenge the actual native recommendation, including plan overrides,
//! with the same sample and pre-decision memory. Never feed either fork back
//! into the policy or log target identities, private options or mode names.
use serde::Serialize;
use std::collections::BTreeMap;
use trace7_rules::observation::PickPurpose;
use trace7_rules::{DecisionPoint, Game, Piece, observation::Observation};

#[derive(Default, Serialize)]
pub(super) struct Audit {
    probes: usize,
    errors: usize,
    changed: usize,
    /// Distinct seat-visible offers tied under the candidate comparator.
    #[cfg(feature = "order-audit")]
    collisions: BTreeMap<String, Hit>,
    /// Alternative commands indistinguishable from the selected offer.
    opaque: BTreeMap<String, Hit>,
    /// Reversal changed a pick and the two legal answers had different
    /// immediate public consequences. These are review leads, not regrets.
    effects: BTreeMap<String, Hit>,
}

#[derive(Serialize)]
struct Hit {
    count: usize,
    first: u32,
}

pub(super) fn reverse(
    v: &mut Observation,
    choose: impl FnOnce(&Observation) -> Result<usize, String>,
) -> Option<Result<usize, ()>> {
    let n = v.offers.len();
    if n < 2 {
        return None;
    }
    v.offers.reverse();
    let index = choose(v);
    v.offers.reverse();
    Some(index.ok().and_then(|i| (n - 1).checked_sub(i)).ok_or(()))
}

// Compare multisets, without assigning significance to physical copies in
// the same state. Only ice has a meaningful slot on the board.
type PublicCard<'a> = (
    &'a str,
    &'static str,
    Option<usize>,
    Option<&'static str>,
    [i16; 5],
);

fn public_cards(g: &Game) -> Vec<PublicCard<'_>> {
    let mut cards = Vec::new();
    let mut visit = |place, zone, pieces: &[Piece]| {
        for (i, p) in pieces.iter().enumerate() {
            let print = g.public_piece(p.uid).map(|p| p.id.name());
            let counters = if print.is_some() {
                [p.advancement, p.credits, p.virus, p.agenda, p.power]
            } else if matches!(zone, "ice" | "root" | "hosted") {
                [p.advancement, 0, 0, 0, 0]
            } else {
                [0; 5]
            };
            cards.push((place, zone, (zone == "ice").then_some(i), print, counters));
        }
    };
    for site in &g.servers {
        visit(site.id.as_str(), "ice", &site.ice);
        for p in site.installations().filter(|p| !site.protects(p.uid)) {
            let zone = if p.host.is_some() { "hosted" } else { "root" };
            visit(site.id.as_str(), zone, std::slice::from_ref(p));
        }
    }
    visit("runner", "rig", &g.rig);
    for (side, p) in [("corp", &g.corp), ("runner", &g.runner)] {
        visit(side, "discard", &p.discard);
        visit(side, "scored", &p.scored);
    }
    cards.sort_unstable();
    cards
}

fn differs(a: &Game, b: &Game) -> Option<&'static str> {
    if (a.is_finished(), a.winner) != (b.is_finished(), b.winner) {
        return Some("result");
    }
    for (x, y) in [(&a.corp, &b.corp), (&a.runner, &b.runner)] {
        if x.points != y.points {
            return Some("score");
        }
        if (x.core, x.tags) != (y.core, y.tags) {
            return Some("core/tags");
        }
        if (x.credits, x.clicks) != (y.credits, y.clicks) {
            return Some("credits/clicks");
        }
        if (x.hand.len(), x.deck.len()) != (y.hand.len(), y.deck.len()) {
            return Some("hand/deck sizes");
        }
    }
    if a.run.as_ref().map(|r| &r.server) != b.run.as_ref().map(|r| &r.server) {
        return Some("run");
    }
    if a.ice_types != b.ice_types || a.chosen_servers != b.chosen_servers {
        return Some("assignment");
    }
    if public_cards(a) != public_cards(b) {
        return Some("board/piles");
    }
    if (a.side, a.phase) != (b.side, b.phase) {
        return Some("next decision");
    }
    None
}

impl Audit {
    pub(super) fn record(
        &mut self,
        point: &DecisionPoint,
        v: &Observation,
        step: u32,
        index: usize,
        reversed: Result<usize, ()>,
    ) {
        self.probes += 1;
        let Ok(other) = reversed else {
            self.errors += 1;
            return;
        };
        let o = &v.offers[index];
        let key = |o: &trace7_rules::observation::Offer| {
            let side = if v.side.is_corp() { "corp" } else { "runner" };
            let source = super::optional::source(point.game(), v).map_or("-", |id| id.name());
            let purpose = o.pick_purpose.map_or(o.kind.key(), PickPurpose::key);
            format!("{side} {} {source} {purpose}", v.phase)
        };
        let count = |counts: &mut BTreeMap<String, Hit>, key| {
            counts
                .entry(key)
                .or_insert(Hit {
                    count: 0,
                    first: step,
                })
                .count += 1;
        };
        let distinct = |i: usize| point.menu()[i] != point.menu()[index];
        if v.offers
            .iter()
            .enumerate()
            .any(|(i, a)| distinct(i) && a == o)
        {
            count(&mut self.opaque, key(o));
        }
        // Include non-selected options so a bad comparison is observable
        // before it changes a trajectory. Count at most once per menu.
        #[cfg(feature = "order-audit")]
        {
            let mut order: Vec<_> = (0..v.offers.len()).collect();
            let cmp = |i: usize, j: usize| trace7_ai::compare_offers(v, &v.offers[i], &v.offers[j]);
            order.sort_unstable_by(|&i, &j| cmp(i, j));
            for pair in order.windows(2) {
                let (i, j) = (pair[0], pair[1]);
                if cmp(i, j).is_eq()
                    && v.offers[i] != v.offers[j]
                    && point.menu()[i] != point.menu()[j]
                {
                    count(&mut self.collisions, key(&v.offers[i]));
                    break;
                }
            }
        }
        if !distinct(other) {
            return;
        }
        self.changed += 1;
        let play = |i| {
            let mut fork = point.clone();
            fork.begin_revision(step);
            fork.play(i)
        };
        let (Ok(a), Ok(b)) = (play(index), play(other)) else {
            self.errors += 1;
            return;
        };
        let Some(effect) = differs(a.game(), b.game()) else {
            return;
        };
        let terms = if o == &v.offers[other] {
            "identical"
        } else {
            "distinct"
        };
        count(&mut self.effects, format!("{} {terms} {effect}", key(o)));
    }
}
