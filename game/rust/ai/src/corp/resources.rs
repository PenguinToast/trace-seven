//! Hard Corp preserves cover in HQ and only exposes income that can pay.
use super::*;
use trace7_rules::cards::{CorpEffect, Event, effects};

/// Conditional credits collected when an operation resolves. Its printed
/// play cost and any ordinary payout are accounted for separately.
#[derive(Clone, Copy)]
pub(super) enum Dividend {
    Hand,
    Rooms,
    Rezzed,
    Advanced(i16),
    Ice(&'static Definition),
}

fn ice_payment(d: &Definition) -> Option<(&trace7_rules::cards::selection::Target, i16)> {
    use trace7_rules::cards::selection::Destination;
    let target = d.target()?;
    let Destination::AdvancementCredits { per, trash: false } = target.destination else {
        return None;
    };
    (!target.remote_root && target.owner == Some(trace7_rules::Side::Corp)).then_some((target, per))
}

pub(super) fn dividend(d: &'static Definition) -> Option<Dividend> {
    use trace7_rules::cards::behavior::Count;
    d.ai.iter()
        .find_map(|h| match h {
            Hint::IncomeCount(Count::Hq) => Some(Dividend::Hand),
            Hint::IncomeCount(Count::RootedRemotes) => Some(Dividend::Rooms),
            Hint::IncomeCount(Count::RezzedIce) => Some(Dividend::Rezzed),
            Hint::AdvancedIncome(rate) => Some(Dividend::Advanced(*rate)),
            _ => None,
        })
        .or_else(|| ice_payment(d).map(|_| Dividend::Ice(d)))
}

impl Seat<'_> {
    /// The caller supplies the number of cards remaining in HQ at payout.
    pub(super) fn dividend_value(&self, dividend: Dividend, hq: i64) -> i64 {
        let servers = &self.view.servers;
        match dividend {
            Dividend::Hand => hq,
            Dividend::Rooms => servers
                .iter()
                .filter(|s| !trace7_rules::run::central(&s.id) && !s.root_slots().is_empty())
                .count() as i64,
            Dividend::Rezzed => self
                .view
                .installed_cards()
                .filter(|ice| {
                    ice.rezzed
                        && ice
                            .id
                            .is_some_and(|id| id.card().kind == trace7_rules::Kind::Ice)
                })
                .count() as i64,
            Dividend::Advanced(rate) => {
                let cards = self
                    .view
                    .installed_cards()
                    .filter(|p| p.counters.advancement > 0)
                    .count();
                i64::from(rate) * cards as i64
            }
            Dividend::Ice(d) => self.ice_dividend(d, None).unwrap_or_default(),
        }
    }

    pub(crate) fn ice_candidate<'a>(
        &'a self,
        p: &'a Seen,
    ) -> Option<trace7_rules::cards::selection::Candidate<'a>> {
        use trace7_rules::cards::selection::Candidate;
        Some(Candidate {
            card: printed(p)?,
            rezzed: p.rezzed,
            attacked: false,
            source: false,
            same_print: false,
            advanceable: p.live_text().is_some_and(|d| d.advanceable(p.rezzed)),
            advancement: p.counters.advancement as i16,
            can_score: false,
            power: p.counters.power as i16,
            faceup: p.rezzed,
            runner_faction: &self.view.runner.identity?.card().faction,
            margin: 0,
            tags: card_tags(self.view.runner.effective_tags()),
        })
    }

    /// A locked advancement grant on ice can secure a server now or
    /// supply a held transfer next turn. The lock follows the original
    /// target, not the agenda that later receives its counters.
    pub(crate) fn ice_grant(&self, d: &Definition, copy: Option<&str>, fee: i64) -> Option<i64> {
        use trace7_rules::cards::selection::Destination;
        if self.level != ARCHITECT {
            return None;
        }
        let target = d.target()?;
        let Destination::AdvanceAndLock(n) = target.destination else {
            return None;
        };
        if target.remote_root || target.owner.is_some_and(|side| !side.is_corp()) {
            return None;
        }
        let n = i64::from(n);
        let bank = self.credits - fee;
        self.view
            .servers
            .iter()
            .flat_map(|s| s.ice.iter().map(move |p| (s, p)))
            .filter(|(_, p)| copy.is_none_or(|uid| p.uid == uid))
            .filter_map(|(site, p)| {
                if !(target.eligible)(self.ice_candidate(p)?) {
                    return None;
                }
                let mut value = if self.preload_finish(p, n, bank, copy.is_none().then_some(d)) {
                    88
                } else {
                    0
                };
                if p.rezzed
                    && !p.suppressed
                    && let Some(raised) = self.armored_after(p, site, n)
                {
                    let before = self.guard(site, bank);
                    let after = self.coverage_with(
                        site,
                        bank,
                        defense::Layer::Substitute {
                            slot: p,
                            alternative: &raised,
                        },
                    );
                    if !before.stop && (after.stop || after.toll > before.toll) {
                        value = value.max(42)
                            + (after.toll - before.toll).clamp(0, 6)
                            + 6 * i64::from(after.stop);
                    }
                }
                Some(value)
            })
            .max()
    }

    /// Quote a payment on one physical ice, without selling the defense.
    /// The operation chooses the best layer. Its picker quotes only the
    /// nominated copy. Virtual advancement never increases this payment.
    pub(crate) fn ice_dividend(&self, d: &Definition, copy: Option<&str>) -> Option<i64> {
        self.ice_dividend_after(d, copy, |p| Some(p.counters.advancement))
    }

    pub(super) fn ice_dividend_after(
        &self,
        d: &Definition,
        copy: Option<&str>,
        balance: impl Fn(&Seen) -> Option<i64>,
    ) -> Option<i64> {
        let (target, per) = ice_payment(d)?;
        self.view
            .servers
            .iter()
            .flat_map(|s| &s.ice)
            .filter(|p| copy.is_none_or(|uid| p.uid == uid))
            .filter_map(|p| {
                let mut candidate = self.ice_candidate(p)?;
                let n = balance(p)?;
                candidate.advancement = i16::try_from(n).ok()?;
                (target.eligible)(candidate).then_some(n * i64::from(per))
            })
            .max()
    }

    /// A net return of one credit is already available as a basic click.
    pub(super) fn net_income_priority(&self, net: i64) -> i64 {
        if net < 2 {
            0
        } else {
            (if self.credits < 12 { 70 } else { 34 }) + net.min(8) * 3
        }
    }

    /// Value the advancement on the selected copy. Wait for a second
    /// counter before exposing it unless this run threatens that server.
    pub(super) fn advancement_bank(&self, a: &Offer) -> Option<i64> {
        if !matches!(
            a.kind,
            OfferKind::Advance | OfferKind::Rez | OfferKind::Ability
        ) {
            return None;
        }
        let d = rules(a)?;
        let first = d.advancement_cash_out(1)?;
        let (site, card) = self.view.servers.iter().find_map(|site| {
            Some((
                site,
                site.root_contents()
                    .find(|p| Some(&p.uid) == a.card.as_ref())?,
            ))
        })?;
        let n = card.counters.advancement;
        let rate = if n == 1 {
            i64::from(d.advancement_cash_out(2)?) - i64::from(first)
        } else {
            i64::from(first)
        };
        let threatened = self.view.run.as_ref().is_some_and(|r| r.server == site.id);
        Some(match a.kind {
            OfferKind::Ability if n > 0 => {
                let counters = i16::try_from(n).ok()?;
                let offered = a.direct_ability()?.advancement_cash_out(counters)?;
                if offered == d.advancement_cash_out(counters)? {
                    110
                } else {
                    0
                }
            }
            OfferKind::Rez if n >= 2 || n > 0 && (threatened || self.credits == 0) => 90,
            OfferKind::Advance if n < 2 && self.credits < 9 && rate - cost(a) > 1 => {
                self.net_income_priority(rate - cost(a))
            }
            OfferKind::Advance if n == 0 => 60,
            OfferKind::Advance if n == 1 => 44,
            _ => 0,
        })
    }

    pub(super) fn shared_hard_policy(&self) -> bool {
        self.level == ARCHITECT && self.shared_policy()
    }

    pub(super) fn shared_policy(&self) -> bool {
        self.level != APPRENTICE
            && self.view.mission.is_none()
            && !self
                .view
                .heist
                .as_ref()
                .is_some_and(|raid| raid.job == trace7_rules::observation::HeistJob::Relay)
    }
    pub(super) fn exposed_income(&self, s: &Server, d: &Definition) -> bool {
        if !self.shared_hard_policy()
            || self.view.phase != "action"
            || self.clicks != 1
            || self.credits < 10
            || self.hand.len() as i64 > self.view.corp.limit
            || !s.ice.is_empty()
            || !s.root_slots().is_empty()
            || !d.ai.iter().any(|h| matches!(h, Hint::DeferredIncome))
        {
            return false;
        }
        let runner = &self.view.runner;
        let rewarded = self
            .identity_rules()
            .any(|d| d.triggers.iter().any(|t| t.on == Event::FirstAccessTrash));
        self.rig().filter_map(|p| p.live_text()).any(|d| {
            let alternative = d.modifiers.iter().any(|m| match *m {
                Modifier::TrashToAccessTrashDraw(_) => true,
                Modifier::AccessTrashWithGrip(n) => rewarded && usize::from(n) <= runner.hand_size,
                _ => false,
            });
            alternative || rewarded && d.ai.iter().any(|h| matches!(h, Hint::TrashPayoff))
        })
    }

    /// Recycle even a modest card before finishing an optional shuffle.
    /// The ordinary decline score would otherwise outrank it after the
    /// Corp has already removed the asset from play. Restrict this to the
    /// Archives recycler, as HQ rescue and advancement have different costs.
    pub(super) fn archive_recycling(&self, a: &Offer) -> Option<i64> {
        use trace7_rules::{cards::ice::Pick, observation::Interaction};
        // Shuffling out of HQ also recycles cards, but protect_hq_pick
        // weighs the remaining steals against losing cover in hand.
        if matches!(a.interaction, Some(Interaction::ShuffleFromHq)) {
            return None;
        }
        if let Some(Interaction::IcePick(Pick::ShuffleIntoDeck)) = a.interaction {
            // Reload from Archives before thinning HQ. With no next
            // mandatory draw left, even a card in HQ can buy a turn.
            let corp = &self.view.corp;
            let value = self.hq_preservation(a.id?);
            if corp.discard.iter().any(|p| Some(&p.uid) == a.card.as_ref()) {
                return Some(100 + value);
            }
            return Some(if corp.deck == 0 { 90 - value / 3 } else { -10 });
        }
        let done = crate::choices::closes_selection(a);
        if done
            && self.view.corp.deck == 0
            && self.view.offers.iter().any(|o| {
                matches!(
                    o.interaction,
                    Some(Interaction::IcePick(Pick::ShuffleIntoDeck))
                )
            })
        {
            // Decline normally beats a marginal transfer. It cannot
            // beat the only way to survive the next mandatory draw.
            return Some(0);
        }
        if !done && a.pick_purpose != Some(PickPurpose::Recycle) {
            return None;
        }
        let from_asset = self
            .view
            .focus
            .as_ref()
            .and_then(rules)
            .and_then(research::recycler)
            .is_some();
        if !from_asset {
            // The recurring shuffle has its own agenda rescue bid.
            // A generic 145 would put it below restoring a damage asset.
            if self.shared_hard_policy()
                && self
                    .view
                    .focus
                    .as_ref()
                    .is_some_and(|p| p.id.is_some_and(assets::recycler))
            {
                return None;
            }
            return (a.pick_purpose == Some(PickPurpose::Recycle) && !a.unselect && agenda(a))
                .then_some(145);
        }
        if done {
            return self
                .view
                .offers
                .iter()
                .any(|p| p.pick_purpose == Some(PickPurpose::Recycle))
                .then_some(-5);
        }
        if a.unselect {
            return Some(-10);
        }
        let picked = self
            .view
            .corp
            .discard
            .iter()
            .find(|p| Some(&p.uid) == a.card.as_ref())?;
        let id = picked.id?;
        if let Some(points) = crate::prizes::prize(id, true) {
            return Some(200 + points as i64);
        }
        Some(self.hq_preservation(id))
    }

    /// With no clicks left, another operation or ice won't protect the
    /// pile this turn. Move a match point into HQ only if that changes
    /// the risk across both sites. Restrict the trigger to direct access
    /// and free steals so one payment cannot buy multiple prizes.
    fn rescue_after_score(&self, a: &Offer) -> Option<i64> {
        let v = self.view;
        if !self.shared_hard_policy()
            || !agenda(a)
            || !v.active.is_corp()
            || self.clicks > 0
            || self.hand.len() as i64 >= v.corp.limit
            || !near_win(&v.runner, self.archive_points(None))
            || near_win(&v.runner, self.archive_points(a.card.as_deref()))
            || self.steal_once(true)
        {
            return None;
        }
        let site = self.server("archives");
        let free = |id| matches!(self.attack_stake(site, id), Some((0, _)));
        if self.steal_taxes(site).points > 0
            || self.breach_risk(site, 1, free)?.1 < 1.
            || !self.can_contest(site, a.id?, self.guard(site, self.credits))
        {
            return None;
        }
        let mut next = v.clone();
        let n = next
            .corp
            .discard
            .iter()
            .position(|p| Some(&p.uid) == a.card.as_ref())?;
        next.hand.push(next.corp.discard.remove(n));
        next.corp.hand_size += 1;
        let held = Seat {
            view: &next,
            hand: &next.hand,
            estimates: Default::default(),
            new_server: Server::default(),
            ..*self
        };
        let risk = held.central_exposure_risk();
        (risk < 1.).then(|| 200 + (100. * (1. - risk)).round() as i64)
    }
    pub(super) fn restore_priority(&self, a: &Offer) -> Option<i64> {
        let v = self.view;
        if a.kind != OfferKind::Select
            || !v
                .corp
                .discard
                .iter()
                .any(|p| Some(&p.uid) == a.card.as_ref())
            || !v.focus.as_ref()?.id.is_some_and(|id| {
                effects(id, Event::Scored)
                    .any(|e| matches!(e, Effect::Corp(CorpEffect::OptionalRecover)))
            })
        {
            return None;
        }
        // Score rewards have their own priorities, including the ordinary
        // low bid for an unneeded card. Do not reprice a rejected refill
        // as a way to dilute HQ during an attack.
        self.rescue_after_score(a)
            .or_else(|| self.score_recovery(a))
            .or(Some(30))
    }

    fn score_recovery(&self, a: &Offer) -> Option<i64> {
        let v = self.view;
        let built = self.protected_rooms();
        // Recover a missing guard while building. With enough rooms,
        // use the board to fund the next scoring operation instead.
        if printed(a)?.kind == Kind::Ice
            && built < 3
            && !self
                .hand
                .iter()
                .any(|p| printed(p).is_some_and(|c| c.kind == Kind::Ice))
        {
            return Some(189);
        }
        let d = rules(a)?;
        let place =
            d.ai.iter()
                .any(|h| matches!(h, Hint::ProtectedRemoteAdvancement));
        let cash = remotes::remote_income(d);
        if self.hand.iter().any(|p| p.id == a.id) {
            return (place || cash).then_some(88);
        }
        // A funded immediate score takes precedence in remote_choice.
        if cash && built >= 2 && self.credits < 6 {
            return Some(188);
        }
        if place {
            return Some(170);
        }
        if !self.shared_hard_policy() {
            return None;
        }
        if self.credits >= 10 {
            let next_draw = i64::from(self.clicks == 0);
            if d.ai.iter().any(|h| matches!(h, Hint::FlexibleIncome))
                && v.corp.deck - next_draw >= 5
                && self.hand.len() as i64 + next_draw <= v.corp.limit - 2
            {
                return Some(115);
            }
            if printed(a)?.kind == Kind::Upgrade
                && v.servers
                    .iter()
                    .any(|s| remote(s) && !s.ice.is_empty() && s.root_slots().is_empty())
            {
                return Some(110);
            }
        }
        if d.play.iter().any(|e| e.credit_gain().is_some()) {
            return Some(
                if !self.hand.is_empty()
                    && d.play.contains(&Effect::Corp(CorpEffect::TrashFromHand))
                {
                    77
                } else {
                    94
                },
            );
        }
        None
    }
    pub(super) fn reserve_upgrade(&self, site: &Server, price: i64) -> bool {
        if !self.shared_hard_policy()
            || !remote(site)
            || site.root_contents().count() != 1
            || !self.hand.iter().any(agenda)
        {
            return false;
        }
        let v = self.view;
        let gate = &site.root_slots()[0];
        let Some(trash) = gate
            .print()
            .filter(|p| p.card().kind == Kind::Upgrade)
            .and_then(|p| self.trash_price(gate, p, true))
        else {
            return false;
        };
        let Some(run) = v.run.as_ref() else {
            return false;
        };
        let Some(ice) = run.ice.as_ref() else {
            return false;
        };
        price > i64::from(printed(ice).and_then(|p| p.cost).unwrap_or(0))
            && v.offers.iter().any(|a| a.kind == OfferKind::Continue)
            && v.offers.iter().any(|a| {
                a.kind == OfferKind::Rez
                    && a.card.as_ref() == Some(&gate.uid)
                    && self.credits - price < a.rez_pool_cost()
            })
            && !site
                .ice
                .iter()
                .take(run.position.saturating_sub(1))
                .any(|p| p.rezzed)
            && self
                .layer_cost(ice)
                .map(|q| q.total())
                .is_some_and(|fee| fee < price && fee + trash <= self.runner_funds(site).ordinary)
    }
}
