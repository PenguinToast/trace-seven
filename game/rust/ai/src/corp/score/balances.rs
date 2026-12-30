//! Physical advancement balances in one branch of score discovery. An
//! agenda receives steps in Progress.counters. Other installed cards
//! retain their public balances until a move changes a particular copy.
use super::*;

pub(super) fn installed(v: &Observation) -> impl DoubleEndedIterator<Item = &Seen> {
    v.servers
        .iter()
        .flat_map(|s| s.ice.iter().chain(&s.root))
        .chain(&v.rig)
}

#[derive(Default, Clone, Copy)]
pub(super) struct Balances {
    // At most one new balance per search step. Moving every counter
    // clears the defaults, including runner-side physical counters.
    writes: [(u16, i16); MAX_DEPTH as usize],
    used: u8,
    drained: bool,
}

impl Balances {
    pub(super) fn unchanged(&self) -> bool {
        self.used == 0 && !self.drained
    }
    fn count(&self, index: usize, card: &Seen) -> i64 {
        for &(slot, n) in self.writes[..self.used as usize].iter().rev() {
            if index == usize::from(slot) {
                return i64::from(n);
            }
        }
        if self.drained {
            0
        } else {
            card.counters.advancement
        }
    }

    fn set(&mut self, slot: usize, n: i64) -> Option<()> {
        *self.writes.get_mut(self.used as usize)? = (slot.try_into().ok()?, n.try_into().ok()?);
        self.used += 1;
        Some(())
    }
}

pub(crate) fn transfer_all(d: &Definition) -> bool {
    matches!(
        d.play,
        [Effect::Corp(CorpEffect::Orders(
            Orders::MoveAllAdvancements
        ))]
    )
}

impl Search<'_, '_, '_> {
    pub(super) fn donor_step(
        &self,
        movement: Move,
        state: &mut Progress,
        first: bool,
    ) -> Option<i64> {
        let v = self.seat.view;
        let sources = || {
            installed(v)
                .enumerate()
                .filter(|(_, p)| p.uid != self.target.uid)
        };
        match movement {
            Move::Deposit(n, filter) => {
                // Select a real, advanceable layer. Concentrating counters
                // makes them available to one limited transfer or payout.
                let (slot, count) = sources()
                    .filter_map(|(ix, p)| {
                        if printed(p)?.kind != Kind::Ice {
                            return None;
                        }
                        let mut terms = self.seat.ice_candidate(p)?;
                        let count = state.balances.count(ix, p);
                        terms.advancement = count.try_into().ok()?;
                        let permitted = match filter {
                            Some(rule) => (rule.eligible)(terms),
                            None => terms.advanceable,
                        };
                        permitted.then_some((ix, count))
                    })
                    .max_by_key(|&(i, n)| (n, std::cmp::Reverse(i)))?;
                state.balances.set(slot, count + n)?;
                if first {
                    state.donor_target = Some(slot);
                }
                Some(0)
            }
            Move::Withdraw(amount, from) if state.installed => {
                let (ix, p, n) = if let Some(ix) = from {
                    let p = installed(v).nth(ix)?;
                    (ix, p, amount)
                } else {
                    let (ix, p, n) = sources()
                        .filter_map(|(ix, p)| {
                            let n = state.balances.count(ix, p).min(amount);
                            (n > 0 && printed(p)?.side.is_corp() && (!agenda(p) || left(p) > 0))
                                .then_some((ix, p, n))
                        })
                        .max_by_key(|&(i, p, n)| {
                            (donor_priority(p, n, state.need), std::cmp::Reverse(i))
                        })?;
                    (ix, p, n)
                };
                let count = state.balances.count(ix, p);
                if count < n {
                    return None;
                }
                state.balances.set(ix, count - n)?;
                Some(n)
            }
            Move::Collect if state.installed => {
                let sum: i64 = sources().map(|(ix, p)| state.balances.count(ix, p)).sum();
                state.balances = Balances {
                    drained: true,
                    ..Balances::default()
                };
                (sum > 0).then_some(sum)
            }
            _ => None,
        }
    }

    pub(super) fn payout(&self, dividend: Dividend, state: &Progress) -> i64 {
        let v = self.seat.view;
        match dividend {
            Dividend::Advanced(rate) => {
                let n = installed(v)
                    .enumerate()
                    .filter(|(ix, p)| p.uid != self.target.uid && state.balances.count(*ix, p) > 0)
                    .count();
                (n as i64 + i64::from(state.installed && state.counters > 0)) * i64::from(rate)
            }
            Dividend::Ice(d) => self
                .seat
                .ice_dividend_after(d, None, |p| {
                    let ix = installed(v).position(|q| q.uid == p.uid)?;
                    Some(state.balances.count(ix, p))
                })
                .unwrap_or_default(),
            other => {
                self.seat.dividend_value(other, state.hq as i64)
                    + i64::from(
                        matches!(other, Dividend::Rooms) && self.fills_room && state.installed,
                    )
            }
        }
    }
}

impl Seat<'_> {
    /// Does preloading this guard make a held agenda finishable next turn?
    /// Compare the same three-click search with and without the grant.
    /// Neither side assumes a favorable draw or new cash from the board.
    pub(in crate::corp) fn preload_finish(
        &self,
        guard: &Seen,
        n: i64,
        bank: i64,
        played: Option<&Definition>,
    ) -> bool {
        if self.view.corp.deck <= 0
            || !self.hand.iter().any(agenda)
            || !self.hand.iter().filter_map(rules).any(|d| {
                transfer_all(d)
                    || matches!(
                        d.order_rule,
                        Some(Rule::Transfer {
                            ice_only: false,
                            ..
                        })
                    )
                    || matches!(dividend(d), Some(Dividend::Ice(_) | Dividend::Advanced(_)))
            })
        {
            return false;
        }
        let Some(ix) = installed(self.view).position(|p| p.uid == guard.uid) else {
            return false;
        };
        let mut loaded = Balances::default();
        if loaded.set(ix, guard.counters.advancement + n).is_none() {
            return false;
        }
        let mut hand = self.hand.to_vec();
        if let Some(d) = played
            && let Some(i) = hand
                .iter()
                .position(|p| rules(p).is_some_and(|r| std::ptr::eq(r, d)))
        {
            hand.remove(i);
        }
        let future = Seat {
            hand: &hand,
            credits: bank,
            clicks: 3,
            estimates: Default::default(),
            new_server: Server::default(),
            ..*self
        };
        let prepared = Preparation {
            balances: loaded,
            ..Default::default()
        };
        future.prepared_finish(prepared, None)
            > future.prepared_finish(Preparation::default(), None)
    }

    fn prepared_finish(&self, prep: Preparation, occupied: Option<&str>) -> Option<(bool, i64)> {
        self.hand
            .iter()
            .filter(agenda)
            .filter_map(|p| {
                self.scoring_rooms()
                    .filter(|site| Some(site.id.as_str()) != occupied)
                    .filter_map(|site| {
                        self.completion(p, Location::Hand(site, None), None, Some(0), prep)
                            .map(|l| (l.wins, l.quality.0))
                    })
                    .max()
            })
            .max()
    }

    /// A placement can grow when another protected server has a root.
    /// Compare banking against completing one more room. Assume no new
    /// draws, no rez of the new card and no use of its site for the prize.
    pub(in crate::corp) fn prepare_protected_placement(&self) -> Option<usize> {
        if self.opponent.is_none()
            || self.clicks < 1
            || self.view.corp.deck < 2
            || !self.hand.iter().any(agenda)
            || !self.hand.iter().filter_map(rules).any(remotes::placement)
            || !self.guard(self.server("hq"), self.credits).stop
        {
            return None;
        }
        let mut rooms = self
            .view
            .servers
            .iter()
            .filter(|site| remote(site) && site.root.is_empty() && !site.ice.is_empty());
        let first = rooms.next()?;
        rooms.next()?;
        let future = Seat {
            clicks: 3,
            credits: self.credits + self.clicks,
            estimates: Default::default(),
            new_server: Server::default(),
            ..*self
        };
        let saving = future.prepared_finish(Preparation::default(), None);
        self.view.offers.iter().position(|a| {
            if a.kind != OfferKind::Play
                || !legal(a)
                || a.server.as_deref() != Some(first.id.as_str())
                || !printed(a).is_some_and(|f| matches!(f.kind, Kind::Asset | Kind::Upgrade))
            {
                return false;
            }
            let hand: Vec<_> = self
                .hand
                .iter()
                .filter(|p| Some(&p.uid) != a.card.as_ref())
                .cloned()
                .collect();
            let after = Seat {
                credits: future.credits - 1 - cost(a),
                hand: &hand,
                estimates: Default::default(),
                new_server: Server::default(),
                ..future
            };
            let prep = Preparation {
                extra_protected: true,
                ..Default::default()
            };
            after.prepared_finish(prep, Some(&first.id)) > saving
        })
    }
}
