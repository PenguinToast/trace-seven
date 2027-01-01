//! Physical counters belong to individual installations. Complete every
//! change first, then derive the effects of the resulting position. In
//! particular, one payment may change several other programs' strength.
use super::*;

#[derive(Clone, Copy)]
pub(crate) struct Stock {
    pub virus: i64,
    pub power: i64,
}

impl From<&Seen> for Stock {
    fn from(card: &Seen) -> Self {
        Self {
            virus: card.counters.virus,
            power: card.counters.power,
        }
    }
}

/// Only copies whose physical stock changed, or which left on a purge.
/// Ordinary installs and sacrifices stay with the route's rig changes.
#[derive(Default)]
pub(crate) struct Balances {
    stock: std::collections::BTreeMap<String, Option<Stock>>,
    pub(super) payment: Option<crate::accounts::InstallSpend>,
}

impl Balances {
    pub(crate) fn is_empty(&self) -> bool {
        self.stock.is_empty()
    }

    pub(crate) fn get(&self, uid: &str) -> Option<Stock> {
        *self.stock.get(uid)?
    }

    pub(crate) fn remove(&mut self, card: &Seen) {
        self.stock.insert(card.uid.clone(), None);
    }

    pub(crate) fn change(&mut self, card: &Seen) -> &mut Stock {
        self.stock
            .entry(card.uid.clone())
            .or_insert_with(|| Some(card.into()))
            .as_mut()
            .expect("counter payment requires a holder")
    }

    fn stock(&self, card: &Seen) -> Option<Stock> {
        self.stock
            .get(&card.uid)
            .copied()
            .unwrap_or_else(|| Some(card.into()))
    }
}

impl Seat<'_> {
    pub(crate) fn with_counters<T>(
        &self,
        changes: &Balances,
        site: &str,
        evaluate: impl FnOnce(&Seat<'_>) -> T,
    ) -> T {
        if let Some(paid) = &changes.payment {
            self.with_payment(paid, |next| {
                next.with_stock_from(next, changes, site, evaluate)
            })
        } else {
            self.with_stock_from(self, changes, site, evaluate)
        }
    }

    /// Removing a host also removes any donor it carried. Compare the two
    /// complete rigs, including changes that cost no counters themselves.
    pub(super) fn with_stock_from<T>(
        &self,
        prior: &Seat<'_>,
        changes: &Balances,
        site: &str,
        evaluate: impl FnOnce(&Seat<'_>) -> T,
    ) -> T {
        let shared = |card: &Seen| {
            let before = card
                .virus_donor(prior.rig())
                .map_or(0, |p| p.counters.virus);
            let after = card
                .virus_donor(self.rig())
                .and_then(|p| changes.stock(p))
                .map_or(0, |s| s.virus);
            (before, after)
        };
        if changes.is_empty()
            && (std::ptr::eq(self, prior)
                || !self.rig().any(|p| {
                    let (old, new) = shared(p);
                    old != new
                }))
        {
            return evaluate(self);
        }
        let update = |card: &mut Seen| {
            let Some(stock) = changes.stock(card) else {
                return false;
            };
            let donor = shared(card);
            if stock.virus != card.counters.virus
                || stock.power != card.counters.power
                || donor.0 != donor.1
            {
                self.reprice_counters(card, self.server(site), donor, |p| {
                    p.counters.virus = stock.virus;
                    p.counters.power = stock.power;
                });
            }
            true
        };
        fn keep(card: &mut Seen, apply: &impl Fn(&mut Seen) -> bool) -> bool {
            if !apply(card) {
                return false;
            }
            card.hosted.retain_mut(|child| keep(child, apply));
            true
        }
        let update_tree = |host: &mut Seen| keep(host, &update);
        let mut view = self.view.clone();
        view.rig.retain_mut(update_tree);
        let installed = self
            .projected_install
            .cloned()
            .and_then(|mut p| update_tree(&mut p).then_some(p));
        for ice in view.servers.iter_mut().flat_map(|s| &mut s.ice) {
            if !ice.hosted.is_empty() {
                let old = Self::hosted_strength(ice, |p| shared(p).0);
                ice.hosted.retain_mut(update_tree);
                let new = Self::hosted_strength(ice, |p| shared(p).1);
                ice.strength = ice.strength.map(|n| n + new - old);
            }
        }
        evaluate(&Seat {
            view: &view,
            projected_install: installed.as_ref(),
            estimates: Default::default(),
            new_server: Server::default(),
            ..*self
        })
    }
}
