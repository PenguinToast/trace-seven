//! Hard Corp: with open centrals, race rather than wait for a wall
//! that cannot be drawn. Keep tutors, installs, and recycling on a single
//! valuation of the same public card effects.
use super::*;
use trace7_rules::cards::{
    CorpEffect, Event, Selection, effects, orders::Rule, selection::Destination,
};

fn funds_rez(id: PrintId, d: &Definition) -> bool {
    id.card().kind == Kind::Asset
        && d.bonuses.recurring.is_some_and(|r| {
            (r.accepts)(trace7_rules::cards::bonuses::Spend::Rez {
                card: id,
                here: false,
            })
        })
}

fn searches_alliance(id: PrintId) -> bool {
    definition(id).is_some_and(|d| {
        d.abilities.iter().any(|a| {
            a.effects().iter().any(|e| {
                matches!(
                    e,
                    Effect::Corp(CorpEffect::SelectCards(Selection::Alliance))
                )
            })
        })
    })
}

pub(crate) fn recycler(id: PrintId) -> bool {
    effects(id, Event::TurnStarted)
        .any(|e| matches!(e, Effect::Corp(CorpEffect::RecycleIfChosen(_))))
}

pub(super) fn expansion_income(id: PrintId) -> i64 {
    if !definition(id).is_some_and(|d| d.triggers.iter().any(|t| t.on == Event::RemoteCreated)) {
        return 0;
    }
    effects(id, Event::RemoteCreated)
        .filter_map(|e| match e {
            Effect::Gain(n) => Some(i64::from(n)),
            _ => None,
        })
        .sum()
}

fn publicity_income(id: PrintId) -> bool {
    definition(id).is_some_and(|d| d.ai.iter().any(|h| matches!(h, Hint::PublicityIncome)))
}

pub(crate) fn public_transfer(d: &Definition) -> Option<i64> {
    let Rule::Target(pick) = d.order_rule? else {
        return None;
    };
    let Destination::MoveAdvancement(amount) = pick.destination else {
        return None;
    };
    Some(i64::from(amount))
}

/// Install-faceup metadata makes these agendas eligible recipients
/// before their first advance. Use it in both demand and completion.
pub(crate) fn public_recipient(id: PrintId) -> bool {
    id.card().kind == Kind::Agenda
        && definition(id).is_some_and(|d| d.modifiers.contains(&Modifier::InstallFaceup))
}

impl Seat<'_> {
    /// Don't fund the engine for points already scored or stolen.
    /// From the other seat only public installations and the
    /// remaining unordered registration can imply such a target.
    pub(crate) fn needs_public_transfer(&self) -> bool {
        if self
            .view
            .servers
            .iter()
            .flat_map(Server::root_contents)
            .any(|p| p.print().is_some_and(public_recipient))
        {
            return true;
        }
        if self.corp() {
            self.hand
                .iter()
                .any(|p| p.print().is_some_and(public_recipient))
                || self
                    .remaining_corp_deck()
                    .is_some_and(|l| l.iter().any(|(&id, &n)| n > 0 && public_recipient(id)))
        } else {
            self.opponent.is_some_and(|l| {
                l.keys().any(|&id| {
                    public_recipient(id) && self.memory.knowledge.copies(Some(l), id) > 0
                })
            })
        }
    }
}

fn hit(id: PrintId) -> bool {
    definition(id).is_some_and(|d| {
        d.requires_tagged() && d.play.iter().any(|e| matches!(e, Effect::Damage(_, 4..)))
    })
}

fn tag_trace(id: PrintId) -> bool {
    definition(id).is_some_and(|d| {
        d.requires_previous_success()
            && d.trace
                .is_some_and(|t| matches!(t.success, [Effect::Tag(1)]))
    })
}

impl Seat<'_> {
    /// A deck built around assets can afford to create unprotected remotes
    /// for recurring triggers. Leave dedicated archives recovery, ambushes
    /// and occupied servers to their own installation plans.
    pub(super) fn swarm_asset(&self, action: &Offer, site: &Server, d: &Definition) -> bool {
        site.root_slots().is_empty()
            && site.ice.is_empty()
            // A deferred payout can load counters on rez without giving
            // the Corp any income until it spends another action.
            && d.triggers.iter().any(|t| {
                t.on == Event::TurnStarted
                    || t.on == Event::Rezzed
                        && !d.ai.iter().any(|h| matches!(h, Hint::DeferredIncome))
            })
            && d.ambush(AccessSite::Installed).is_none()
            && research::recycler(d).is_none()
            && self.ice_profile().swarm
            && !(printed(action).is_some_and(|c| c.unique)
                && self
                    .view
                    .servers
                    .iter()
                    .flat_map(Server::root_contents)
                    .any(|p| p.id == action.id))
    }

    /// Recurring engines are worth protecting or denying when they
    /// have a use. The Runner knows only the allowed list and public rooms.
    pub(crate) fn asset_engine(&self, id: PrintId) -> bool {
        let v = self.view;
        if recycler(id) && !v.corp.discard.is_empty() {
            return true;
        }
        if searches_alliance(id) && v.corp.deck > 1 {
            let list = if self.corp() { self.own } else { self.opponent };
            return list.is_some_and(|list| list.keys().any(|x| x.card().has_subtype("alliance")));
        }
        expansion_income(id) > 0
            && if self.corp() {
                self.ice_profile().swarm
                    || self
                        .hand
                        .iter()
                        .filter(|p| {
                            p.id != Some(id) && printed(*p).is_some_and(|f| f.kind == Kind::Asset)
                        })
                        .take(2)
                        .count()
                        == 2
            } else {
                v.servers
                    .iter()
                    .filter(|s| remote(s) && !s.root_slots().is_empty())
                    .take(2)
                    .count()
                    == 2
            }
    }

    fn ice_free(&self) -> bool {
        self.own.is_some_and(|list| {
            !list.is_empty()
                && list
                    .iter()
                    .all(|(id, &count)| count == 0 || id.card().kind != Kind::Ice)
        })
    }

    /// Allocate the install's existing value before practice variation.
    /// This keeps the same priority when a spare wall improves the site.
    pub(super) fn protect_assets(&self, ranks: &mut [f64], conceal: bool) {
        if !self.shared_hard_policy() || self.opponent.is_none() || self.view.phase != "action" {
            return;
        }
        let empty = |s: &Server| remote(s) && s.root_slots().is_empty() && !s.ice.is_empty();
        if !self.view.servers.iter().any(empty) || self.expand_remotes() {
            return;
        }
        let reserve = self.hand.iter().any(agenda)
            || self
                .memory
                .knowledge
                .top()
                .is_some_and(|id| id.card().kind == Kind::Agenda);
        let offers = &self.view.offers;
        for (i, a) in offers.iter().enumerate() {
            if a.kind != OfferKind::Play
                || a.server.as_deref() != Some("new")
                || !legal(a)
                || a.card.is_none()
            {
                continue;
            }
            let Some(id) = a.id.filter(|id| id.card().kind == Kind::Asset) else {
                continue;
            };
            let Some(d) = definition(id) else { continue };
            // The last-click exposure veto applies to an open bank.
            // Keep its underlying value if the ice can stop that trash.
            let exposed = self.exposed_income(&self.new_server, d);
            let value = if exposed {
                self.income_install(id, a).unwrap_or_default() as f64 / 10.
            } else {
                ranks[i]
            };
            if value <= 0.
                || crate::income::start_bonus(d).is_some()
                || d.ambush(AccessSite::Installed).is_some()
                || trap_fee(d).is_some()
                || conceal && self.disguise_value(a).is_some()
                || self.expansion_pays(i)
            {
                continue;
            }
            let bank = self.credits - cost(a);
            let funded = bank - i64::from(id.card().cost.unwrap_or_default());
            if funded < 0 {
                continue;
            }
            // Only equivalent legal offers for this physical copy compete.
            let sites: Vec<_> = offers
                .iter()
                .enumerate()
                .filter_map(|(j, other)| {
                    if other.kind != a.kind
                        || other.card != a.card
                        || !legal(other)
                        || cost(other) != cost(a)
                        || other.click_cost != a.click_cost
                    {
                        return None;
                    }
                    let site = self.server(other.server.as_deref()?);
                    empty(site).then_some((j, site))
                })
                .collect();
            if sites.len() <= usize::from(reserve) {
                continue;
            }
            // Reserve the best scoring room before charging the asset's
            // own rez. Only a spare still worth defending can replace new.
            let saved = if reserve {
                self.best_asset_room(&sites, bank, None, false)
            } else {
                None
            };
            if let Some(j) = self.best_asset_room(&sites, funded, saved, exposed) {
                ranks[j] = ranks[j].max(value);
                ranks[i] = 0.;
            }
        }
    }

    fn best_asset_room(
        &self,
        sites: &[(usize, &Server)],
        budget: i64,
        skip: Option<usize>,
        must_stop: bool,
    ) -> Option<usize> {
        sites
            .iter()
            .filter(|(j, _)| Some(*j) != skip)
            .map(|&(j, s)| (j, s, self.coverage_after(s, budget, None)))
            .filter(|(_, _, g)| g.stop || !must_stop && g.tax > 0.)
            .max_by(|(_, a, x), (_, b, y)| {
                x.stop
                    .cmp(&y.stop)
                    .then_with(|| x.tax.total_cmp(&y.tax))
                    .then_with(|| a.ice.len().cmp(&b.ice.len()))
                    .then_with(|| y.paid.cmp(&x.paid))
            })
            .map(|(j, _, _)| j)
    }

    /// Creating the remote can itself pay, including a setup rez that
    /// the turn planner can actually afford before the install.
    fn expansion_pays(&self, i: usize) -> bool {
        self.view
            .servers
            .iter()
            .flat_map(Server::root_contents)
            .any(|p| p.rezzed && !p.suppressed && p.id.is_some_and(|id| expansion_income(id) > 0))
            || self.asset_setup(i).is_some_and(|j| {
                self.view.offers[j]
                    .id
                    .is_some_and(|id| expansion_income(id) > 0)
            })
    }

    pub(super) fn buy_bank(&self, a: &Offer, site: &Server, d: &Definition) -> Option<i64> {
        if self.level != ARCHITECT {
            return None;
        }
        let id = a.id?;
        let kind = id.card().kind;
        let duplicate = || {
            self.view
                .servers
                .iter()
                .flat_map(Server::root_contents)
                .any(|p| p.id == Some(id))
        };
        if kind == Kind::Upgrade && crate::income::deposit(d).is_some() {
            return Some(
                if !site.ice.is_empty() && self.view.corp.deck >= 4 && !duplicate() {
                    73
                } else {
                    0
                },
            );
        }
        if kind != Kind::Asset || a.server.as_deref() != Some("new") {
            return None;
        }
        if let Some(rank) = self.savings_install(id, i64::from(id.card().cost.unwrap_or_default()))
        {
            return Some(if duplicate() { 0 } else { rank });
        }
        let rank = self.income_install(id, a)?;
        Some(if self.exposed_income(site, d) {
            0
        } else if rank > 0 && self.swarm_asset(a, site, d) {
            rank.max(80)
        } else {
            rank
        })
    }

    fn income_install(&self, id: PrintId, offer: &Offer) -> Option<i64> {
        use crate::income::AssetBank;
        if let Some(n) = crate::income::opening_income(id) {
            let fee = i64::from(id.card().cost?) + cost(offer);
            let value = self.opening_surplus(n) - fee;
            return Some(if value > 1 && fee <= self.credits {
                self.net_income_priority(value).min(71)
            } else {
                0
            });
        }
        let bank = AssetBank::read(id)?;
        let load = definition(id)?.credits_loaded_on_rez();
        let price = i64::from(id.card().cost.unwrap_or_default());
        let refill = matches!(bank, AssetBank::Refill { .. });
        let turns = (self.view.corp.deck - i64::from(refill && self.clicks < 2)).max(0);
        let value = bank.surplus(turns, load) - price;
        let duplicate = self
            .view
            .servers
            .iter()
            .flat_map(Server::root_contents)
            .any(|p| {
                p.id == Some(id)
                    && (id.card().unique
                        || !p.suppressed
                            && (!p.rezzed || self.remaining_bank_value(p).is_some_and(|v| v > 1)))
            });
        if value <= 1
            || duplicate && (id.card().unique || matches!(bank, AssetBank::Withdrawal { .. }))
        {
            return Some(0);
        }
        Some(match bank {
            AssetBank::Withdrawal { per_click, .. } => {
                let deferred = if self.credits <= 8 { 67 } else { 43 };
                // The installation buys its first income actions now.
                // Charge a basic wage for each withdrawal. Only the
                // remaining proceeds can justify playing it like a
                // transaction before an opponent can trash the asset.
                let fee = cost(offer) + price;
                if self.compare_corp_plans() && self.credits >= fee {
                    let paid =
                        AssetBank::collect(per_click, load, self.clicks - action_clicks(offer));
                    deferred.max(self.net_income_priority(paid.credits - paid.clicks - fee))
                } else {
                    deferred
                }
            }
            AssetBank::Refill { .. } if self.clicks < 2 || duplicate && self.credits >= 10 => 49,
            AssetBank::Refill { .. } => 76,
            _ => 71,
        })
    }

    /// A start-of-turn transfer with an empty reservoir needs a click
    /// *before* the deadline. Refill only the copy due to run dry.
    pub(super) fn refill_bank(&self, a: &Offer) -> Option<i64> {
        use crate::income::AssetBank;
        if self.level != ARCHITECT || !matches!(a.kind, OfferKind::Rez | OfferKind::Ability) {
            return None;
        }
        let id = a.id?;
        let bank @ AssetBank::Refill {
            per_turn,
            per_click,
        } = AssetBank::read(id)?
        else {
            return None;
        };
        let p = self
            .view
            .servers
            .iter()
            .flat_map(Server::root_contents)
            .find(|p| Some(&p.uid) == a.card.as_ref())?;
        let balance = p.counters.credit;
        // A reactivated source may still hold counters. Let the normal
        // turn-start window collect those without spending another click.
        if a.kind == OfferKind::Rez && balance >= per_turn {
            return None;
        }
        let price = if a.kind == OfferKind::Rez {
            a.rez_pool_cost()
        } else {
            0
        };
        let turns = self.view.corp.deck;
        if !self.view.active.is_corp()
            || self.clicks == 0
            || p.suppressed
            || !(self.view.phase == "action" || self.view.window == Some("response"))
            || balance >= per_turn
            || (turns * per_turn - balance).min(per_click) <= 1
            || bank.surplus(turns, balance) <= price
            || self.breaks_reserve(self.credits - price, None)
        {
            return Some(0);
        }
        Some(if self.credits < 14 { 85 } else { 45 })
    }

    pub(super) fn prepare_savings(&self, a: &Offer) -> Option<i64> {
        use crate::income::{Savings, deposit};
        if self.level != ARCHITECT || !matches!(a.kind, OfferKind::Ability | OfferKind::Rez) {
            return None;
        }
        let id = a.id?;
        let d = definition(id)?;
        if deposit(d).is_some() {
            if a.kind == OfferKind::Ability {
                let p = self
                    .view
                    .servers
                    .iter()
                    .flat_map(Server::root_contents)
                    .find(|p| Some(&p.uid) == a.card.as_ref())?;
                return self.deposit_priority(a, d, p, self.credits < 14);
            }
        } else if a.kind != OfferKind::Rez || Savings::read(id).is_none() {
            return None;
        }
        let timing = if matches!(
            Savings::read(id),
            Some(Savings::Interest { .. } | Savings::Income)
        ) {
            self.view.window == Some("start-window")
        } else {
            self.clicks > 0 && (self.view.phase == "action" || self.view.window == Some("response"))
        };
        Some(
            if self.view.active.is_corp()
                && timing
                && !self.breaks_reserve(self.credits - a.rez_pool_cost(), None)
            {
                86
            } else {
                0
            },
        )
    }

    fn investment(&self, id: PrintId) -> Option<i64> {
        let d = definition(id)?;
        let roots = || self.view.servers.iter().flat_map(Server::root_contents);
        let copies = roots().filter(|p| p.id == Some(id)).count();
        if copies > 0 && id.card().unique {
            return Some(-10);
        }
        let corp = &self.view.corp;
        if funds_rez(id, d) {
            return Some(if copies == 0 {
                90
            } else if self.credits < 6 {
                60
            } else {
                20
            });
        }
        if recycler(id) {
            return Some(if corp.deck < 8 || corp.discard.iter().any(agenda) {
                110
            } else {
                60
            });
        }
        if searches_alliance(id) {
            return Some(if copies > 0 { 10 } else { 80 });
        }
        None
    }

    fn alliance_value(&self, source: PrintId, id: PrintId) -> i64 {
        if !id.card().has_subtype("alliance") {
            return -10;
        }
        if source == id || self.hand.iter().any(|p| p.id == Some(id)) {
            return 0;
        }
        self.investment(id).unwrap_or(30)
    }

    pub(super) fn alliance_plan(&self, a: &Offer, id: PrintId) -> Option<i64> {
        if id.card().kind != Kind::Asset {
            return None;
        }
        let d = definition(id)?;
        if self
            .view
            .servers
            .iter()
            .flat_map(Server::root_contents)
            .any(agenda)
        {
            return None;
        }
        if self.level == ARCHITECT && searches_alliance(id) {
            // The tutor pays one click for an installation. Require a
            // compatible target in our own remaining list and enough
            // time to use it before revealing the source.
            let active = self.view.active.is_corp()
                && (self.view.phase == "action" || self.view.window == Some("response"));
            if !active || self.view.corp.deck <= 1 || self.clicks == 0 {
                return Some(0);
            }
            let pool = self.remaining_corp_deck()?;
            let best = pool
                .keys()
                .map(|&print| self.alliance_value(id, print))
                .max()
                .unwrap_or_default()
                .max(0);
            return Some(match a.kind {
                OfferKind::Ability => best,
                OfferKind::Rez if !self.breaks_reserve(self.credits - a.rez_pool_cost(), None) => {
                    best
                }
                OfferKind::Play if a.server.as_deref() == Some("new") => {
                    best.min(self.investment(id).unwrap_or_default())
                }
                _ => 0,
            });
        }
        let identity = definition(self.view.corp.active_identity?)?;
        if identity.remote_access_fee() == 0 {
            return None;
        }
        if a.kind == OfferKind::Rez && funds_rez(id, d) {
            return Some(180);
        }
        if a.kind == OfferKind::Play && id.card().kind == Kind::Asset {
            let value = self.investment(id)?;
            return Some(if a.server.as_deref() == Some("new") {
                value
            } else {
                0
            });
        }
        None
    }

    pub(super) fn horizontal_offer(&self, a: &Offer) -> Option<i64> {
        if !matches!(
            a.kind,
            OfferKind::Advance | OfferKind::Play | OfferKind::Ability | OfferKind::Rez
        ) {
            return None;
        }
        let id = a.id?;
        let d = definition(id)?;
        if self.view.phase != "action" || !self.view.active.is_corp() {
            return None;
        }
        if self.ice_free()
            && !self
                .view
                .servers
                .iter()
                .flat_map(Server::root_contents)
                .any(agenda)
        {
            let access = d.ambush(AccessSite::Installed);
            let new = a.kind == OfferKind::Play && a.server.as_deref() == Some("new");
            if id.card().kind == Kind::Asset {
                if a.kind == OfferKind::Play && d.ambush(AccessSite::Other).is_some() {
                    return Some(0);
                }
                if access.is_some_and(|hit| hit.grows())
                    && self.own?.keys().any(|&id| {
                        definition(id).is_some_and(|d| {
                            matches!(
                                d.order_rule,
                                Some(Rule::Transfer {
                                    ice_only: false,
                                    amount_limit: Some(_),
                                    ..
                                })
                            )
                        })
                    })
                    && !self
                        .view
                        .servers
                        .iter()
                        .flat_map(Server::root_contents)
                        .any(|p| p.counters.advancement >= 2)
                {
                    if a.kind == OfferKind::Advance && self.credits >= 4 {
                        return Some(100);
                    }
                    if new && self.clicks >= 3 && self.credits >= 5 {
                        return Some(90);
                    }
                }
            }
            if new && agenda(a) && publicity_income(id) {
                let need = i64::from(id.card().advancement?);
                if need <= 3
                    && self.credits >= need
                    && !near_win(&self.view.runner, i64::from(id.card().points?))
                {
                    return Some(110);
                }
            }
        }
        self.alliance_plan(a, id)
    }

    /// Compatibility depends on the projected counters and printed play
    /// conditions, not on matching titles. A spent copy cannot complete
    /// the plan without an explicit recovery.
    pub(super) fn available_tag_hit(&self, tags: i64, aside: Option<PrintId>) -> bool {
        let projection = trace7_rules::play::PlayForecast::after_tags(&self.view.runner, tags);
        let eligible = |id: PrintId| {
            id.card().kind == Kind::Operation
                && definition(id).is_some_and(|d| {
                    d.requires_tags()
                        && d.can_damage()
                        && projection.requirements(d).met_or_offered(false)
                })
        };
        let mut skip = aside;
        self.hand.iter().filter_map(|p| p.id).any(|id| {
            if skip == Some(id) {
                skip = None;
                false
            } else {
                eligible(id)
            }
        }) || self
            .remaining_corp_deck()
            .is_some_and(|list| list.keys().copied().any(eligible))
    }

    /// A single removable tag is worth more if it enables two attacks.
    /// Earlier tactical searches can still use the trace to win now.
    pub(super) fn bank_trace(&self, id: PrintId) -> bool {
        self.practice
            && self.level == ARCHITECT
            && id.card().kind == Kind::Operation
            && tag_trace(id)
            && self.available_tag_hit(1, None)
    }

    /// A zero-card R&D lets a recurring recycler choose the mandatory
    /// draw. Secure the two damage sources before bringing back the tag.
    fn keep_for_kill(&self, id: PrintId, discard: bool) -> Option<i64> {
        let list = self.own?;
        if self.view.corp.deck > 0
            || !list.keys().any(|&id| tag_trace(id))
            || !list.iter().any(|(&id, &n)| n >= 2 && hit(id))
        {
            return None;
        }
        let hits = self
            .hand
            .iter()
            .filter_map(|p| p.id)
            .filter(|&id| hit(id))
            .count();
        if discard {
            return (hit(id)
                && hits <= 2
                && self
                    .view
                    .servers
                    .iter()
                    .flat_map(Server::root_contents)
                    .any(|p| p.rezzed && !p.suppressed && p.id.is_some_and(recycler)))
            .then_some(-10);
        }
        ((hit(id) && hits < 2)
            || (tag_trace(id) && hits >= 2 && !self.hand.iter().any(|p| p.id == Some(id))))
        .then_some(180)
    }

    pub(super) fn asset_choice(&self, a: &Offer) -> Option<i64> {
        if let Some(value) = self
            .start_resource_choice(a)
            .or_else(|| self.elective_reward(a))
        {
            return Some(value);
        }
        if let Some(value) = self.recycle_choice(a) {
            return Some(value);
        }
        if a.pick_purpose == Some(PickPurpose::Discard) {
            return self.keep_for_kill(a.id?, true);
        }
        let source = self.view.focus.as_ref()?.id?;
        if let Some(server) = a.server.as_deref()
            && source.card().kind == Kind::Asset
            && !self
                .view
                .servers
                .iter()
                .flat_map(Server::root_contents)
                .any(agenda)
            && let Some(value) = self.investment(source)
        {
            return Some(if server == "new" && value > 0 {
                100 + value
            } else {
                0
            });
        }
        if publicity_income(source) && self.ice_free() {
            return a.amount.map(|n| 10 + 10 * n);
        }
        if a.kind != OfferKind::Select || a.server.is_some() {
            return None;
        }
        let id = a.id?;
        if recycler(source) {
            if let Some(rank) = self.keep_for_kill(id, false) {
                return Some(rank);
            }
            return Some(if agenda(a) {
                200
            } else {
                let investment = self.investment(id);
                let value = investment.unwrap_or(20);
                if value > 0
                    && let Some(rank) = self.recycle_pressure(id)
                {
                    return Some(rank);
                }
                let engine = id.card().kind == Kind::Asset
                    && definition(id).is_some_and(|d| {
                        self.scoring_asset(Some(id), d)
                            || crate::income::start_bonus(d).is_some_and(|b| {
                                b.available(true, self.view.corp.deck) && b.credits > 0
                            })
                    });
                // Declining scores 96. Replenish useful engines and
                // otherwise avoid diluting R&D just to make a selection.
                if self.view.corp.deck == 0
                    || value > 0 && (engine || investment.is_some_and(|rank| rank > 20))
                {
                    // Leave the tactical hit (180) and agenda rescue (200) first.
                    100 + value.clamp(0, 150) / 2
                } else {
                    value
                }
            });
        }
        if definition(source).and_then(public_transfer).is_some() {
            let copy = self
                .view
                .servers
                .iter()
                .flat_map(Server::root_contents)
                .find(|p| Some(&p.uid) == a.card.as_ref())?;
            return Some(if agenda(copy) && left(copy) > 0 {
                220 - 10 * left(copy)
            } else {
                0
            });
        }
        if searches_alliance(source) {
            // The chooser's neutral decline is 96. Keep the installation
            // valuation relative to that baseline on the second menu.
            let score = self.alliance_value(source, id);
            return Some(if score > 0 { 96 + score } else { 0 });
        }
        None
    }
}
