//! A support rez depends on the funded action that would actually win
//! the menu. Reconsider the position after each intermediate rez.
use super::*;
use trace7_rules::cards::{CorpEffect, Cost, Event, behavior::Damage, effects};

fn collect_loss(id: PrintId) -> bool {
    effects(id, Event::AgendaScored)
        .any(|e| matches!(e, Effect::Corp(CorpEffect::LoseRunnerCredits(_))))
}

pub(crate) fn end_with_tag(d: &Definition) -> bool {
    d.abilities.iter().any(|a| {
        matches!(a.cost, Cost::RemoveTag) && a.effects().contains(&Effect::Corp(CorpEffect::EndRun))
    })
}

impl Seat<'_> {
    pub(super) fn magistrate_before_score(&self, score: &Offer) -> Option<usize> {
        let n = i64::from(printed(score)?.points?);
        if self.view.runner.credits <= 0 || near_win(&self.view.corp, n) {
            return None;
        }
        self.view
            .offers
            .iter()
            .position(|a| a.kind == OfferKind::Rez && a.id.is_some_and(collect_loss))
    }

    /// Invest a click only when a live partner can return more than
    /// the basic credit it replaces. Keep rezzed and unrezzed prices
    /// separate so an already quoted discount is never counted twice.
    pub(super) fn pair_local_discount(
        &self,
        a: &Offer,
        d: &Definition,
        site: &Server,
    ) -> Option<i64> {
        if !self.shared_hard_policy() || site.root_slots().is_empty() {
            return None;
        }
        let face = printed(a)?;
        let price = i64::from(face.cost?);
        let discount = crate::income::root_discount(d);
        if discount <= 0 && !campaign(a) {
            return None;
        }
        if face.unique
            && self
                .view
                .servers
                .iter()
                .flat_map(Server::root_contents)
                .any(|p| p.id == a.id)
            || face.has_subtype("region")
                && site
                    .root_slots()
                    .iter()
                    .any(|p| printed(p).is_some_and(|c| c.has_subtype("region")))
        {
            return Some(0);
        }
        let (saving, due) = if discount > 0 {
            let partner = site
                .root_contents()
                .filter(|p| {
                    !p.suppressed
                        && !p.rezzed
                        && (campaign(*p)
                            || crate::runner::access_trace::restriction(p).is_some()
                                && (site.root_contents().any(agenda)
                                    || self.hand.iter().any(agenda)))
                })
                .map(defense::fee)
                .max()?;
            let saved = discount.min(partner) - price;
            (saved, partner - saved)
        } else {
            if site
                .root_slots()
                .iter()
                .any(|p| printed(p).is_none_or(|c| c.kind != Kind::Upgrade))
            {
                return None;
            }
            let saved = site
                .root_contents()
                .filter(|p| !p.suppressed)
                .filter_map(|p| {
                    Some(crate::income::root_discount(rules(p)?).min(price) - defense::fee(p))
                })
                .max()?;
            (saved, price - saved)
        };
        (saving > cost(a) + 1 && due + cost(a) <= self.credits).then_some(70 + 4 * saving.min(5))
    }

    /// When the full-price offer is absent, open the discount just
    /// before the campaign pays. Otherwise wait for the paired quote.
    pub(super) fn unlock_campaign(&self, source: &Seen, d: &Definition, fee: i64) -> bool {
        let discount = crate::income::root_discount(d);
        self.shared_hard_policy()
            && discount > fee
            && self.view.active.is_corp()
            && self.view.window == Some("start-window")
            && self.view.servers.iter().any(|s| {
                s.root_contents().any(|p| p.uid == source.uid)
                    && s.root_contents().any(|p| {
                        let due = fee + (defense::fee(p) - discount).max(0);
                        !p.rezzed
                            && !p.suppressed
                            && campaign(p)
                            && defense::fee(p) > self.credits
                            && due <= self.credits
                            && !self.breaks_reserve(self.credits - due, None)
                    })
            })
    }

    /// Compare the chosen root rez with buying a reusable account
    /// first. Charge the account's full price so existing funds are not
    /// spent twice. Ice uses the engine's exact paired quote instead.
    pub(super) fn funded_root(&self, pick: &Offer) -> Option<(i64, usize)> {
        if self.level != ARCHITECT || pick.kind != OfferKind::Rez || pick.rez_pool_cost() == 0 {
            return None;
        }
        let target = pick.id?;
        if target.card().kind == Kind::Ice {
            return None;
        }
        let direct = pick.rez_pool_cost();
        self.view
            .offers
            .iter()
            .enumerate()
            .filter_map(|(i, a)| {
                if a.kind != OfferKind::Rez || !legal(a) || a.id == Some(target) {
                    return None;
                }
                let source = a.id?;
                let d = definition(source)?;
                let mut funds = crate::income::rez_balance(d, target);
                let discount = crate::income::root_discount(d);
                if discount > 0
                    && self.view.servers.iter().any(|s| {
                        s.root_contents().any(|p| Some(&p.uid) == a.card.as_ref())
                            && s.root_contents()
                                .any(|p| Some(&p.uid) == pick.card.as_ref())
                    })
                {
                    funds += discount;
                }
                let price = a.credit_cost + (direct - funds).max(0);
                (funds > 0
                    && price <= direct
                    && self
                        .view
                        .servers
                        .iter()
                        .flat_map(Server::root_contents)
                        .any(|p| Some(&p.uid) == a.card.as_ref() && !p.suppressed))
                .then_some((price, i))
            })
            .min()
    }

    /// A spare click spent developing first can close this whole-turn
    /// opportunity. Require cash alone to replace the basic credits and
    /// enough room for the agendas even if none of the installs is safe.
    pub(super) fn develop_before_spending(&self) -> Option<(usize, i64)> {
        if self.level != ARCHITECT {
            return None;
        }
        self.view.offers.iter().enumerate().find_map(|(i, a)| {
            if !matches!(a.kind, OfferKind::Rez | OfferKind::Ability) || !legal(a) {
                return None;
            }
            let Some(crate::income::DevelopmentPayout { clicks, gain, draw }) =
                rules(a).and_then(crate::income::development_payout)
            else {
                return None;
            };
            let fee = if a.kind == OfferKind::Rez {
                a.rez_pool_cost()
            } else {
                cost(a)
            };
            (self.clicks == clicks
                && gain - fee >= clicks
                && self.view.corp.deck > draw
                && !self.spends_last_turns(draw)
                && self.hand.iter().filter(agenda).count() as i64 + draw <= self.view.corp.limit
                && !self
                    .view
                    .servers
                    .iter()
                    .flat_map(Server::root_contents)
                    .any(agenda))
            .then_some((i, gain - fee + draw - clicks))
        })
    }

    pub(crate) fn asset_setup(&self, choice: usize) -> Option<usize> {
        let v = self.view;
        let pick = &v.offers[choice];
        if let Some((_, rez)) = self.funded_root(pick) {
            return Some(rez);
        }
        if let Some(rez) = self.upgrade_before(pick) {
            return Some(rez);
        }
        let ice = pick.kind == OfferKind::Rez && printed(pick).is_some_and(|p| p.kind == Kind::Ice);
        let double = pick.kind == OfferKind::Play
            && pick.server.is_none()
            && pick.click_cost > 1
            && printed(pick).is_some_and(|p| p.has_subtype("double"));
        let times = pick.prior_actions + 1;
        let creates = self.level == ARCHITECT
            && pick.kind == OfferKind::Play
            && pick.server.as_deref() == Some("new");
        if !ice && !double && !creates && times == 1 && pick.click_cost <= 1 {
            return None;
        }
        v.offers.iter().position(|a| {
            if a.kind != OfferKind::Rez || !legal(a) || self.credits < cost(a) + cost(pick) {
                return false;
            }
            let Some(id) = a.id else {
                return false;
            };
            if id.card().kind != Kind::Asset {
                return false;
            }
            if creates {
                let gain = assets::expansion_income(id);
                let net = gain - a.rez_pool_cost();
                if gain > 0
                    && (net >= 0 || self.asset_engine(id))
                    && !self.breaks_reserve(self.credits + net - cost(pick), None)
                {
                    return true;
                }
            }
            if ice && effects(id, Event::IceRezzed).any(|e| matches!(e, Effect::Load(_))) {
                return true;
            }
            let Some(d) = definition(id) else {
                return false;
            };
            if double && d.modifiers.contains(&Modifier::FirstDoubleDiscount) {
                return !v
                    .servers
                    .iter()
                    .flat_map(Server::root_contents)
                    .any(|p| p.id == Some(id) && p.rezzed && !p.suppressed);
            }
            d.repeat_refund().is_some_and(|refund| {
                use trace7_rules::cards::economy::RepeatBasis::*;
                match refund.basis {
                    ActionsThisTurn => times == usize::from(refund.threshold),
                    ClicksWhileActive => pick.click_cost >= i64::from(refund.threshold),
                }
            })
        })
    }

    /// The turn-start threat can drain a credit instead of tagging.
    /// Price it as recurring pressure, never as a guaranteed tag.
    fn tag_asset(&self, a: &Offer) -> Option<i64> {
        if self.level != ARCHITECT
            || !matches!(a.kind, OfferKind::Play | OfferKind::Rez)
            || printed(a)?.kind != Kind::Asset
        {
            return None;
        }
        let v = self.view;
        let d = rules(a)?;
        let start = crate::income::tag_pressure(d);
        if !start
            && !d
                .ai
                .iter()
                .any(|h| matches!(h, Hint::TaggedAfterSuccess(1..)))
        {
            return None;
        }
        let tagged = v.runner.effective_tags() > 0;
        if a.kind == OfferKind::Play {
            let fee = cost(a) + i64::from(printed(a)?.cost.unwrap_or_default());
            if a.server.as_deref() != Some("new")
                || self.credits - fee < 3
                || self.breaks_reserve(self.credits - fee, None)
            {
                return None;
            }
            return if start {
                Some(68)
            } else {
                self.live_tag_pressure().then_some(84)
            };
        }
        let after = self.credits - a.rez_pool_cost();
        let ready = if start {
            v.active.is_corp() && self.clicks == 0 && after >= 2
        } else {
            // Wait until a tagged run reaches a different server.
            tagged
                && v.run.as_ref().is_some_and(|r| {
                    r.phase == "approach-server"
                        && !self
                            .server(&r.server)
                            .root_contents()
                            .any(|p| Some(&p.uid) == a.card.as_ref())
                })
        };
        Some(if ready && !self.breaks_reserve(after, None) {
            105
        } else {
            0
        })
    }

    pub(super) fn window_asset(&self, a: &Offer) -> Option<i64> {
        if let Some(rank) = self.prepare_savings(a) {
            return Some(rank);
        }
        if let Some(rank) = self.tag_asset(a) {
            return Some(rank);
        }
        if let Some(rank) = self.advancement_bank(a) {
            return Some(rank);
        }
        if !matches!(a.kind, OfferKind::Rez | OfferKind::Ability) || printed(a)?.kind != Kind::Asset
        {
            return None;
        }
        let id = a.id?;
        let d = definition(id)?;
        let v = self.view;
        let run = v.run.as_ref();
        let ice = run
            .filter(|r| r.phase == "approach-ice")
            .and_then(|r| r.ice.as_ref())
            .filter(|p| p.rezzed && !p.suppressed);
        let breach = run
            .filter(|r| r.phase == "approach-server")
            .map(|r| self.server(&r.server));
        let steal = || breach.is_some_and(|s| self.theft_risk(s));
        if self.level == ARCHITECT
            && a.kind == OfferKind::Rez
            && v.active.is_corp()
            && self.clicks == 0
            && v.window == Some("response")
            && self.draw_denial(d)
            && !v
                .servers
                .iter()
                .flat_map(Server::root_contents)
                .any(|p| p.rezzed && !p.suppressed && p.id == Some(id))
            && !self.breaks_reserve(self.credits - a.rez_pool_cost(), None)
        {
            return Some(80);
        }
        if self.level == ARCHITECT
            && a.kind == OfferKind::Rez
            && Self::observer_trash_hit(id, true) > 0
        {
            let imminent = breach.is_some_and(|s| {
                let used = v
                    .servers
                    .iter()
                    .flat_map(Server::root_contents)
                    .find(|p| Some(&p.uid) == a.card.as_ref())
                    .is_some_and(|p| p.used.first().copied().unwrap_or(false));
                Self::observer_trash_hit(id, !s.root_slots().is_empty() && !used) > 0
            });
            let last = v.active.is_corp() && self.clicks == 0 && v.window == Some("response");
            return Some(
                if (imminent || last && self.credits - a.rez_pool_cost() >= 4)
                    && !self.breaks_reserve(self.credits - a.rez_pool_cost(), None)
                {
                    80
                } else {
                    0
                },
            );
        }
        if end_with_tag(d) {
            return Some(
                if v.runner.tags > 0
                    && steal()
                    && breach.is_some_and(|s| {
                        !s.root_contents().any(|p| a.card.as_ref() == Some(&p.uid))
                    })
                {
                    125
                } else {
                    0
                },
            );
        }
        if let Some(crate::income::DevelopmentPayout { clicks, draw, .. }) =
            crate::income::development_payout(d)
        {
            return Some(
                if v.active.is_corp()
                    && (v.phase == "action" || v.window == Some("response"))
                    && self.clicks >= clicks
                    && v.corp.deck > draw
                    && (self.level != ARCHITECT || !self.spends_last_turns(draw))
                {
                    88
                } else {
                    0
                },
            );
        }
        if a.kind != OfferKind::Rez {
            return None;
        }
        if d.modifiers.contains(&Modifier::PreventBreakMarked) {
            return Some(
                if ice.is_some_and(|p| printed(p).is_some_and(|f| f.has_subtype("bioroid"))) {
                    98
                } else {
                    0
                },
            );
        }
        if collect_loss(id) {
            return Some(if steal() { 77 } else { 0 });
        }
        if d.triggers.iter().any(|t| t.on == Event::BeforeNetDamage) {
            let imminent = ice.is_some_and(|p| {
                p.subs.iter().any(|r| {
                    r.effect.net_damage || r.effect.damage_per_tag && v.runner.effective_tags() > 0
                })
            }) || breach.is_some_and(|s| {
                s.root_contents().any(|p| {
                    !p.suppressed
                        && p.id.is_some_and(|id| {
                            [
                                Event::Accessed,
                                Event::AccessedOutsideArchives,
                                Event::AccessedInstalled,
                                Event::Stolen,
                            ]
                            .into_iter()
                            .any(|event| {
                                effects(id, event)
                                    .any(|e| matches!(e, Effect::Damage(Damage::Net, _)))
                            })
                        })
                })
            });
            return Some(if imminent { 74 } else { 0 });
        }
        if d.modifiers.contains(&Modifier::FirstDoubleDiscount)
            || effects(id, Event::IceRezzed).any(|e| matches!(e, Effect::Load(_)))
            || d.repeat_refund().is_some()
        {
            return Some(0);
        }
        None
    }
}
