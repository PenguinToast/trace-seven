//! Compare installing with counters against a conventional install. Only
//! use the acting seat's hand, public credit totals and authorized list.
//! Re-evaluate after each pick; Archives may have turned facedown, an
//! install may have triggered a second install or changed a projected cost.
use super::*;
use trace7_rules::cards::{
    CorpEffect, Orders, Origin,
    orders::{Benefit, Installed},
};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Route {
    Recover(i64),
    Delayed(i64),
}

pub(super) struct Removal<'a> {
    pub price: i64,
    pub tags: i64,
    pub uid: &'a str,
    pub aid: Option<&'a str>,
}

impl Seat<'_> {
    /// A counted batch draws and earns before its first install. Plan
    /// one useful remote placement from the known hand. Later placements
    /// share its server and must use the updated fee and occupancy.
    fn funded_batch_rank(&self, a: &Offer, d: &Definition) -> Option<i64> {
        use trace7_rules::cards::{behavior::Count, orders::InstallLead};
        let spec = d.install_order(false)?;
        if !self.shared_hard_policy()
            || !matches!(
                spec.lead,
                Some(InstallLead::FundAndDraw(
                    Count::RunnerAgendas,
                    Origin::HandTogether(None)
                ))
            )
        {
            return None;
        }
        let n = self.view.runner.scored.len() as i64;
        if n == 0 {
            return Some(0);
        }
        let net = n - cost(a);
        let hand: Vec<_> = self
            .hand
            .iter()
            .filter(|p| a.card.as_ref() != Some(&p.uid))
            .cloned()
            .collect();
        let next = Seat {
            credits: self.credits + net,
            clicks: self.clicks - a.click_cost.max(1),
            hand: &hand,
            estimates: Default::default(),
            new_server: Server::default(),
            ..*self
        };
        let install = self
            .view
            .offers
            .iter()
            .filter_map(|offer| {
                let name = offer.server.as_deref()?;
                if offer.kind != OfferKind::Play
                    || !legal(offer)
                    || !remote(self.server(name))
                    || cost(offer) > next.credits
                {
                    return None;
                }
                let card = hand.iter().find(|p| Some(&p.uid) == offer.card.as_ref())?;
                if !matches!(
                    printed(card)?.kind,
                    Kind::Agenda | Kind::Ice | Kind::Asset | Kind::Upgrade
                ) {
                    return None;
                }
                next.install_value(card, name, cost(offer))
            })
            .fold(0., f64::max);
        let room = self.view.corp.limit - hand.len() as i64;
        let draw = |slots: i64| n.min(slots).min(self.view.corp.deck - 1).max(0);
        // A marginal placement must never lower the value of the
        // credits and cards we can keep while declining every install.
        let payout = net + draw(room);
        let mut best = if payout > 1 { 55 + 6 * payout } else { 0 };
        if install > 0.7 {
            best = best.max((install * 10.).round() as i64 + 6 * (net + draw(room + 1)));
        }
        Some(best)
    }

    /// Quote two independent placements at their current prices. A
    /// second layer on the same server would need a new quote. Each
    /// real picker re-evaluates all sites after payment and reactions.
    pub(super) fn batch_install_rank(&self, a: &Offer, d: &Definition) -> Option<i64> {
        use trace7_rules::cards::orders::{Filter, InstallPrice};
        if let Some(rank) = self.funded_batch_rank(a, d) {
            return Some(rank);
        }
        if self.level != ARCHITECT
            || !matches!(
                d.play,
                [Effect::Corp(CorpEffect::Orders(Orders::InstallSeveral {
                    origin: Origin::Hand,
                    left: 2..,
                }))]
            )
            || d.extra_play_clicks != 0
        {
            return None;
        }
        let spec = d.install_order(false)?;
        if !spec.quote
            || !spec.optional
            || spec.filter != Filter::Any
            || !matches!(spec.price, InstallPrice::Standard)
            || spec.destination.is_some()
            || spec.remote
            || spec.new_remote
        {
            return None;
        }
        let spent = a.card.as_deref()?;
        let bank = self.credits - cost(a);
        let targets = self
            .view
            .offers
            .iter()
            .filter(|o| o.kind == OfferKind::Play && legal(o))
            .filter_map(|o| {
                let name = o.server.as_deref()?;
                let uid = o.card.as_deref()?;
                let card = self.hand.iter().find(|p| p.uid == uid)?;
                let face = printed(card)?;
                // Leave agenda timing to the score planner. Only count
                // infrastructure we can afford to activate afterwards.
                if !matches!(face.kind, Kind::Ice | Kind::Asset | Kind::Upgrade) {
                    return None;
                }
                let reserve = i64::from(face.cost?).max(0);
                let price = cost(o);
                if price + reserve > bank {
                    return None;
                }
                let rank = (self.install_value(card, name, price)? * 10.).round() as i64;
                (rank >= 25).then_some((rank, uid, name, price, reserve))
            })
            .collect::<Vec<_>>();
        let mut best = 0;
        for (i, &(rank, uid, name, price, reserve)) in targets.iter().enumerate() {
            for &(other, next, site, fee, rez) in &targets[..i] {
                let cash = bank - price - fee;
                let available = cash - reserve - rez;
                if uid == next || name == site || available < 0 {
                    continue;
                }
                let bid = rank.max(other) + rank.min(other).min(35) - 10 * cost(a);
                if bid > best
                    && !self.breaks_reserve(available, None)
                    && !self.exposed_hq(&[spent, uid, next], available, 0.5)
                {
                    best = bid;
                }
            }
        }
        Some(best)
    }

    fn install_facts(&self, source_advancement: i16) -> Installed {
        Installed {
            source_advancement,
            removable_tags: card_tags(self.view.runner.tags),
            tagged: self.view.runner.tagged(),
        }
    }

    pub(super) fn blocks_installed_score(&self) -> bool {
        self.view.focus.as_ref().is_some_and(|source| {
            if source.cannot_score
                || matches!(
                    rules(source)
                        .and_then(|d| d.install_order(false))
                        .and_then(|s| s.lead),
                    Some(trace7_rules::cards::orders::InstallLead::SearchWithoutScoring(_))
                )
            {
                return true;
            }
            rules(source)
                .and_then(|d| d.install_order(false))
                .and_then(|spec| spec.after)
                .is_some_and(|after| {
                    matches!(
                        after(self.install_facts(source.counters.advancement as i16)),
                        Some(Benefit::PreventScore)
                    )
                })
        })
    }

    pub(super) fn overwrites_agenda(&self, card: &Seen, site: &Server) -> bool {
        printed(card).is_some_and(|face| matches!(face.kind, Kind::Agenda | Kind::Asset))
            && site.root_slots().iter().any(agenda)
    }

    /// Use the same placement policy for the initial card picker and the
    /// subsequent choice of server. Keep the ice score at full precision
    /// so two equally affordable centrals can differ by a small margin.
    pub(super) fn install_value(&self, card: &Seen, name: &str, price: i64) -> Option<f64> {
        let face = printed(card)?;
        let site = self.server(name);
        if face.kind == Kind::Ice {
            // A fixed second install can move the only available guard
            // away from a scoring attempt we can still defend this turn.
            if self.clicks > 0
                && self.view.active.is_corp()
                && self.hand.iter().any(|p| p.uid == card.uid)
                && !site.root_contents().any(agenda)
                && self
                    .view
                    .servers
                    .iter()
                    .any(|s| s.ice.is_empty() && s.root_contents().any(agenda))
                && !self
                    .hand
                    .iter()
                    .any(|p| p.uid != card.uid && printed(p).is_some_and(|f| f.kind == Kind::Ice))
            {
                return Some(0.);
            }
            // Ordinary action scoring spends a click and often rejects
            // a second scoring lane. A granted free placement can build
            // that lane now. Check the actual defense bought with the
            // remaining bank and avoid thinning HQ into a winning access.
            let mut granted = 0_f64;
            if self.level == ARCHITECT
                && price == 0
                && remote(site)
                && (self.hand.iter().any(agenda) || !site.root_slots().is_empty())
                && !self.exposed_hq(&[&card.uid], self.credits, 0.5)
            {
                let before = self.guard(site, self.credits);
                let after = self.coverage_after(site, self.credits, Some(card));
                if !before.stop && after.stop {
                    granted = 4.;
                } else if !before.stop && after.tax - before.tax >= 1. {
                    granted = (after.tax - before.tax).min(3.);
                }
            }
            // Don't value reinforcing a server if the Corp has no reserve
            // for the existing layers. The placement can still be legal
            // (e.g. waived install cost), including on a mandatory choice.
            return Some(if self.credits < site.ice.len() as i64 {
                // On a mandatory pick prefer a free empty room to a
                // placement that could force existing guards into Archives.
                -1.
            } else {
                self.ice_placement(card, face, site, name).max(granted)
            });
        }
        // A triggered install may fix the destination, including a
        // remote whose root already holds our scoring attempt.
        if self.overwrites_agenda(card, site) {
            // An ordinary placement can be worth zero. Never tie with
            // destroying a prize, including during its own score cost.
            return Some(-100.);
        }
        if face.kind == Kind::Asset
            && site.ice.is_empty()
            && site
                .root_slots()
                .iter()
                .any(|p| printed(p).is_some_and(|f| f.kind == Kind::Asset))
        {
            // A new room offers the same protection without trashing
            // the installed asset, which may itself grant another search.
            return Some(-10.);
        }
        let d = rules(card)?;
        if face.kind == Kind::Agenda
            && (self.blocks_installed_score()
                || self.level == ARCHITECT && self.clicks == 0 && self.view.active.is_corp())
        {
            // Standard staging pays for the install action. The effect
            // granting this placement has already spent that click.
            let ready = Seat {
                credits: self.credits - price,
                clicks: self.clicks + 1,
                estimates: Default::default(),
                new_server: Server::default(),
                ..*self
            };
            return Some(
                if site
                    .root_slots()
                    .iter()
                    .all(|p| printed(p).is_some_and(|f| f.kind == Kind::Upgrade))
                {
                    ready.stage_agenda(card.id, face, site) as f64 / 10.
                } else {
                    0.
                },
            );
        }
        if face.kind == Kind::Asset
            && site.ice.is_empty()
            && site.root_slots().is_empty()
            && research::recycler(d).is_some()
        {
            return Some(
                if self.hand.len() < 4 || self.view.corp.discard.iter().any(agenda) {
                    8.
                } else {
                    4.
                },
            );
        }
        let action = Offer {
            kind: OfferKind::Play,
            id: card.id,
            card: Some(card.uid.clone()),
            server: Some(name.to_owned()),
            credit_cost: price,
            ..Default::default()
        };
        Some(self.corp_play(&action, face, d) as f64 / 10.)
    }

    /// Value the remaining use of a physical installation. A unique
    /// asset here is never its own spare copy, unlike another copy in HQ.
    fn installed_return(&self, site: &Server, card: &Seen) -> Option<i64> {
        let id = card.id?;
        let hold = self.print_preservation(id);
        let value = match id.card().kind {
            Kind::Agenda => return Some(200),
            Kind::Ice if defense::fee(card) <= self.credits => {
                hold.max((10. * self.install_threat(card, site)).round() as i64)
            }
            Kind::Asset if card.rezzed && !card.suppressed => {
                if let Some(remaining) = self.remaining_bank_value(card) {
                    10 * remaining
                } else if rules(card).is_some_and(|d| {
                    research::recycler(d).is_some() && crate::income::click_draw(d).is_none()
                }) && self.view.corp.deck > 3
                    && !self.view.corp.discard.iter().any(agenda)
                {
                    // Its opening draw has already resolved and there is no prize to rescue.
                    20
                } else {
                    hold.max(10 * self.root_income(card))
                }
            }
            _ => hold,
        };
        Some(
            (value + 10 * (card.counters.advancement + card.active_children().count() as i64))
                .min(150),
        )
    }

    pub(super) fn installed_loss(&self, site: &Server, card: &Seen) -> Option<i64> {
        let value = self.installed_return(site, card)?;
        Some(value - self.replacement_return(site, card).unwrap_or(0))
    }

    /// Cost-bound search after giving up a rezzed card. Price only
    /// replacements present in a fully accounted-for R&D. The real
    /// menu still decides eligibility and destination. Cap this option
    /// at the ordinary install click and rez payment it could save.
    fn replacement_return(&self, site: &Server, card: &Seen) -> Option<i64> {
        use trace7_rules::cards::{
            Event, effects_on,
            orders::{Build, Filter, InstallPrice},
        };
        let corp = &self.view.corp;
        if !card.rezzed || corp.identity_used.first() == Some(&true) || corp.deck <= 1 {
            return None;
        }
        let source = corp.active_identity?;
        let price =
            effects_on(source, Event::TrashedOwnRezzed, None, card.id).find_map(|e| match e {
                Effect::Corp(CorpEffect::Build(Build::OfferSearch(price))) if price >= 0 => {
                    Some(price)
                }
                _ => None,
            })?;
        let spec = definition(source)?.install_order(false)?;
        if !matches!(spec.filter, Filter::NonAgenda)
            || !matches!(spec.price, InstallPrice::Free)
            || !matches!(
                (spec.after?)(self.install_facts(0))?,
                Benefit::WaiveRezCredits { .. } | Benefit::RezFree
            )
        {
            return None;
        }
        let pool = self.remaining_corp_deck()?;
        pool.keys()
            .filter_map(|&id| {
                let face = id.card();
                if face.cost != Some(price)
                    || face.unique
                    || definition(id)?.rez_cost.is_some()
                    || !matches!(face.kind, Kind::Asset | Kind::Ice)
                {
                    return None;
                }
                let mut fresh = Seen {
                    id: Some(id),
                    rezzed: face.kind == Kind::Asset,
                    rez_cost: Some(0),
                    ..Default::default()
                };
                for e in trace7_rules::cards::effects(id, Event::Rezzed) {
                    if let Effect::Load(n) = e {
                        fresh.counters.credit += i64::from(n);
                    }
                }
                self.installed_return(site, &fresh)
            })
            .max()
            .map(|payoff| payoff.min(10 * (1 + i64::from(price))))
    }

    /// Some searches offer just a print, without the ordinary install
    /// purpose or site quote. The source declares the granted rez. Rate
    /// those legal ice against the live rig at a fresh remote, then use
    /// the real destination menu for the install tax.
    fn granted_guard(&self) -> Option<usize> {
        use trace7_rules::cards::orders::Filter;
        let source = self.view.focus.as_ref()?;
        let spec = rules(source)?.install_order(false)?;
        if !matches!(spec.filter, Filter::Ice) {
            return None;
        }
        let benefit = (spec.after?)(self.install_facts(source.counters.advancement as i16))?;
        let credits_only = match benefit {
            Benefit::WaiveRezCredits { .. } => true,
            Benefit::RezFree => false,
            _ => return None,
        };
        // A mandatory draw next turn needs the last card of R&D.
        if self.view.corp.deck <= 1
            && trace7_rules::cards::effects(source.id?, trace7_rules::cards::Event::Scored).any(
                |e| {
                    matches!(
                        e,
                        Effect::Corp(CorpEffect::Orders(Orders::InstallFrom(Origin::Search)))
                    )
                },
            )
            && let Some(i) = self
                .view
                .offers
                .iter()
                .position(|a| legal(a) && crate::choices::closes_selection(a))
        {
            return Some(i);
        }
        self.view
            .offers
            .iter()
            .enumerate()
            .filter(|(_, a)| legal(a) && a.kind == OfferKind::Select && a.pick_purpose.is_none())
            .filter_map(|(i, a)| {
                let id = a.id?;
                if id.card().kind != Kind::Ice || credits_only && definition(id)?.rez_cost.is_some()
                {
                    return None;
                }
                let guard = Seen {
                    id: Some(id),
                    ..Default::default()
                };
                let tax = self.install_threat(&guard, self.server("new"));
                (tax > 0.).then_some((i, tax))
            })
            .rev()
            .max_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(i, _)| i)
    }

    fn choose_install(&self) -> Option<usize> {
        use trace7_rules::observation::Interaction;
        let actions = &self.view.offers;
        if self.view.turn == 0 {
            return None;
        }
        // The private look and the destination menu both price the
        // same scoring line, using only the offered rooms and fees.
        if self.level == ARCHITECT
            && !self.blocks_installed_score()
            && let Some((i, _)) = actions
                .iter()
                .enumerate()
                .filter(|(_, a)| legal(a))
                .filter_map(|(i, a)| {
                    let funded = |id: PrintId, name: &str, fee: i64| {
                        self.top_score(id, self.server(name), self.clicks, self.credits - fee)
                    };
                    let rank = match &a.interaction {
                        Some(Interaction::InstallSites(sites)) if a.deck_position.is_some() => {
                            let id = a.id?;
                            sites
                                .iter()
                                .filter_map(|(name, fee)| funded(id, name, (*fee).into()))
                                .max()
                        }
                        None if a.pick_purpose == Some(PickPurpose::Install)
                            && a.server.is_some() =>
                        {
                            let target = self.view.focus.as_ref()?;
                            if !agenda(target)
                                || self
                                    .hand
                                    .iter()
                                    .chain(&self.view.corp.discard)
                                    .any(|p| p.uid == target.uid)
                            {
                                return None;
                            }
                            funded(target.id?, a.server.as_deref()?, cost(a))
                        }
                        _ => None,
                    }?;
                    Some((i, rank))
                })
                .max_by_key(|&(i, rank)| (rank, std::cmp::Reverse(i)))
        {
            return Some(i);
        }
        let mut ranked = false;
        let mut best = None;
        for (i, a) in actions.iter().enumerate().filter(|(_, a)| legal(a)) {
            let score = if let Some(Interaction::InstallSites(sites)) = &a.interaction {
                // An unfunded agenda should not suppress the other
                // quoted installs offered by the same ability.
                if self.remote_choice(a).is_some_and(|rank| rank < 0) {
                    continue;
                }
                // A search grants this print, without disclosing the order
                // of any unseen cards. No deck lookup is needed.
                let offered = Seen {
                    id: Some(a.id?),
                    ..Default::default()
                };
                let card = self
                    .hand
                    .iter()
                    .chain(&self.view.corp.discard)
                    .find(|p| a.card.as_ref() == Some(&p.uid))
                    .unwrap_or(&offered);
                ranked = true;
                sites
                    .iter()
                    .filter_map(|(name, price)| self.install_value(card, name, (*price).into()))
                    .reduce(f64::max)?
            } else if let Some(name) = &a.server
                && a.interaction.is_none()
                && a.pick_purpose == Some(PickPurpose::Install)
            {
                let source = self.view.focus.as_ref()?;
                // A searched asset has a visible print but no link to
                // HQ or Archives. Price its actual rooms just as we
                // priced the quoted sites on the preceding selection.
                if !matches!(printed(source)?.kind, Kind::Ice | Kind::Asset)
                    && !self
                        .hand
                        .iter()
                        .chain(self.view.corp.discard.iter().filter(|p| !agenda(*p)))
                        .any(|card| card.uid == source.uid)
                {
                    return None;
                }
                ranked = true;
                self.install_value(source, name, cost(a))?
            } else if a.answer == Some(false) || a.mode.as_deref() == Some("decline") {
                0.7
            } else {
                return None;
            };
            if best.is_none_or(|(_, old)| score > old) {
                best = Some((i, score));
            }
        }
        best.filter(|_| ranked).map(|(i, _)| i)
    }

    /// An ice subroutine can develop a server without spending a
    /// Corp click. Take the infrastructure while the Runner can still
    /// redirect their next run. On their last click, an ordinary short
    /// agenda can convert the same install into a fully funded score.
    pub(super) fn subroutine_install(&self, a: &Offer) -> Option<i64> {
        let v = self.view;
        if self.level != ARCHITECT
            || !self.practice
            || v.active.is_corp()
            || v.accessing.is_some()
            || a.pick_purpose != Some(PickPurpose::Install)
        {
            return None;
        }
        let run = v.run.as_ref()?;
        let focus = v.focus.as_ref()?;
        if let Some(name) = a.server.as_deref() {
            let site = self.server(name);
            if printed(focus)?.kind == Kind::Ice {
                return Some(
                    (10. * self.ice_placement(focus, printed(focus)?, site, name)).round() as i64,
                );
            }
            if matches!(printed(focus)?.kind, Kind::Agenda | Kind::Asset) {
                if agenda(focus) && run.server == name {
                    return Some(-100);
                }
                if site
                    .root_slots()
                    .iter()
                    .any(|p| printed(p).is_some_and(|f| f.kind != Kind::Upgrade))
                {
                    return Some(-1);
                }
                let guard = self.guard(site, self.credits - cost(a));
                return Some(if guard.stop {
                    130
                } else {
                    30 + (4. * guard.tax.min(12.)).round() as i64
                });
            }
            return None;
        }
        if printed(focus)?.kind != Kind::Ice {
            return None;
        }
        let face = printed(a)?;
        match face.kind {
            Kind::Ice => Some(128 - i64::from(face.cost.unwrap_or_default())),
            Kind::Upgrade => Some(118),
            // Income can fund existing defenses. A recycler can save
            // agendas in Archives even before the current breach.
            Kind::Asset
                if rules(a).is_some_and(|d| income(d) || research::recycler(d).is_some()) =>
            {
                Some(129)
            }
            Kind::Asset => Some(108),
            Kind::Agenda => {
                let needed = i64::from(face.advancement?);
                let text = rules(a)?;
                let ready = v.runner.clicks == 0
                    && v.corp.deck > 0
                    && needed <= 3
                    && self.credits >= needed
                    && text.requirement.is_none()
                    && text.scoring.is_none_or(|r| r.cost_restriction.is_none())
                    && !v.servers.iter().flat_map(Server::root_contents).any(agenda);
                Some(if ready { 188 } else { -5 })
            }
            _ => None,
        }
    }

    /// An opening install separates the ice selection from the server
    /// choice. Price both against this seat's current defenses, including
    /// any ice just placed by an earlier part of the same setup ability.
    pub(super) fn opening_ice(&self, a: &Offer) -> Option<i64> {
        if self.view.turn != 0 || self.view.phase != "choice" {
            return None;
        }
        let terms = definition(self.view.corp.identity?)?.install_order(false)?;
        if !terms.unprotected {
            return None;
        }
        if a.answer == Some(false) || a.mode.as_deref() == Some("decline") {
            return Some(7);
        }
        if a.pick_purpose != Some(PickPurpose::Install) {
            return None;
        }
        let uid = match a.server {
            Some(_) => &self.view.focus.as_ref()?.uid,
            None => a.card.as_ref()?,
        };
        let ice = self.hand.iter().find(|p| p.uid == *uid)?;
        let face = printed(ice)?;
        let rank = match a.server.as_deref() {
            Some(name) => self.ice_placement(ice, face, self.server(name), name),
            None => self
                .view
                .servers
                .iter()
                .filter(|site| site.ice.is_empty())
                .chain(std::iter::once(&self.new_server))
                .map(|site| self.ice_placement(ice, face, site, &site.id))
                .fold(0., f64::max),
        };
        Some((10. * rank).round() as i64)
    }

    /// A hand install with a turn-long lock can put counters on a trap
    /// or prepare a score behind ice. Neither the card picker nor the
    /// operation itself should mistake this for a same-turn score.
    pub(crate) fn locked_counters(&self, card: &impl Visible) -> Option<i64> {
        let d = rules(card)?;
        if !matches!(
            d.play,
            [Effect::Corp(CorpEffect::Orders(Orders::InstallFrom(
                Origin::Hand
            )))]
        ) {
            return None;
        }
        let order = d.install_order(false)?;
        if !order.new_remote || !matches!(order.filter, trace7_rules::cards::orders::Filter::Root) {
            return None;
        }
        let Some(Benefit::AdvanceAndLockUntilCorp(n)) = order.after?(self.install_facts(0)) else {
            return None;
        };
        Some(i64::from(n))
    }

    /// Even drawing the entire stack can't furnish this payment. Quote
    /// the agenda alone, without a paid ambush or a hit after the steal.
    /// A heap recovery could change the estimate on a later turn.
    pub(super) fn exceeds_runner_supply(&self, d: &Definition) -> bool {
        let r = &self.view.runner;
        let available = r.hand_size as i64 + r.deck;
        prizes::entry_cards(d, AccessSite::Installed, 0, 0) > available
            && self.entry_grip(self.server("new"), d, 0, 0) > available
    }

    pub(super) fn locked_target(
        &self,
        n: i64,
        cash: i64,
        clicks: i64,
        spent: &str,
    ) -> Option<(&Seen, i64)> {
        // A facedown threat can force a run even without a gate.
        // Do not offer the Runner a winning steal to set it up.
        if let Some(target) = self.hand.iter().find(|p| {
            agenda(*p)
                && !p.cannot_score
                && left(p) <= n
                && self.threatens_limit(p)
                && p.id
                    .and_then(|id| prizes::prize(id, false))
                    .is_some_and(|v| !near_win(&self.view.runner, v as i64))
                && !self.exposed_hq(&[spent, &p.uid], cash, 1.)
        }) {
            return Some((target, 120));
        }
        // A locked install can use the same protection as an ordinary
        // one. Reserve enough clicks and credits to close on the next turn.
        if self.shared_hard_policy()
            && self.view.corp.deck > 0
            && let Some(target) = self.hand.iter().find(|p| {
                let need = (left(p) - n).max(0);
                agenda(*p)
                    && !p.cannot_score
                    && need <= 3
                    && rules(*p).is_some_and(|d| self.exceeds_runner_supply(d))
                    && p.id.is_some_and(|id| {
                        advances_fit(id, 0, cash + self.start_income() + 3 - need, n, need)
                    })
                    && !self.exposed_hq(&[spent, &p.uid], cash, 1.)
            })
        {
            return Some((target, 110));
        }
        if self.level == ARCHITECT
            && clicks >= 1
            && !self.funded_existing()
            && !self
                .view
                .servers
                .iter()
                .any(|s| s.root_contents().any(agenda))
            && let Some((target, Some(gate))) = self.best_install(Route::Delayed(n), cash, clicks)
            && !self.exposed_hq(&[spent, &target.uid, &gate.uid], cash, 1.)
        {
            return Some((target, 110));
        }
        self.hand
            .iter()
            .filter_map(|p| {
                use trace7_rules::cards::{Event, Selection, behavior::Damage, effects};
                let id = p.id?;
                let d = rules(p)?;
                if id.card().kind != Kind::Asset
                    || !d.advanceable
                    || self.exposed_hq(&[spent, &p.uid], cash, 1.)
                {
                    return None;
                }
                if let Some(hit) = d.ambush(AccessSite::Installed).filter(|h| h.grows()) {
                    let severe = self.severe_ambush(hit, cash, n)?;
                    let core = hit.kind() == Damage::Core;
                    return Some((
                        p,
                        if severe {
                            100
                        } else if core {
                            90
                        } else {
                            80
                        },
                    ));
                }
                let mut advanced = p.clone();
                advanced.counters.advancement = n;
                let payout = d.advancement_cash_out(n as i16).is_some_and(|gain| {
                    i64::from(gain) > defense::fee(p) + 2
                        && cash + self.start_income() >= defense::fee(p)
                });
                let score = effects(id, Event::Accessed).any(|e| {
                    matches!(
                        e,
                        Effect::Corp(CorpEffect::SelectCards(Selection::ScoreByAdvancement))
                    )
                }) && self.hand.iter().filter(agenda).any(|q| left(q) <= n);
                (payout || score || self.activated_cost(&advanced, cash).is_some())
                    .then_some((p, 80))
            })
            .max_by_key(|(_, rank)| *rank)
    }

    pub(super) fn locked_pick(&self) -> Option<usize> {
        let focus = self.view.focus.as_ref()?;
        let n = self.locked_counters(focus)?;
        let (target, _) = self.locked_target(n, self.credits, self.clicks, &focus.uid)?;
        self.view
            .offers
            .iter()
            .position(|a| legal(a) && a.card.as_ref() == Some(&target.uid))
    }

    fn install_route(&self, card: &impl Visible) -> Option<Route> {
        let d = rules(card)?;
        d.play.iter().find_map(|e| match *e {
            Effect::Corp(CorpEffect::Orders(Orders::InstallPair { counters, .. })) => {
                Some(Route::Delayed(counters.into()))
            }
            Effect::Corp(CorpEffect::Orders(Orders::InstallFrom(Origin::Archives))) => {
                let benefit = d.install_order(false)?.after?(self.install_facts(0));
                match benefit {
                    Some(Benefit::Advance(n)) if n > 0 => Some(Route::Recover(n.into())),
                    _ => None,
                }
            }
            _ => None,
        })
    }

    /// Project once-per-turn reductions into the next encounter. A new
    /// layer has no hosted viruses. Exclude a removal that the Runner
    /// cannot pay for even after clicking for credits before the run.
    pub(super) fn removal_price(&self, gate: &Seen, room: &Server) -> Option<i64> {
        self.removal_tool(gate, room, &[]).map(|r| r.price)
    }

    pub(super) fn removal_tool(
        &self,
        gate: &Seen,
        room: &Server,
        spent: &[&str],
    ) -> Option<Removal<'_>> {
        use trace7_rules::cards::eligibility::IceRemoval;
        let strength = self.guard_quote(gate, room)?.encountered();
        let cash = self.contest_bank(3);
        let ready = || {
            self.rig()
                .filter(|p| !spent.contains(&p.uid.as_str()))
                .filter_map(|p| Some((p, p.live_text()?)))
                .flat_map(|(p, d)| d.timing.ice_removal.iter().map(move |&method| (p, method)))
        };
        let protected = !gate.can_lower_in_encounter();
        let viruses: i64 = ready()
            .filter_map(|(p, m)| {
                matches!(m, IceRemoval::ReducePerVirus).then_some(p.counters.virus)
            })
            .sum();
        let strength = strength - if protected { 0 } else { viruses };
        ready()
            .filter_map(|(p, method)| {
                if !matches!(method, IceRemoval::DerezPerPower | IceRemoval::Trash { .. }) {
                    return None;
                }
                let reset;
                let tool = if self.view.active.is_corp() && p.used.iter().any(|&v| v) {
                    reset = Seen {
                        used: Default::default(),
                        ..p.clone()
                    };
                    &reset
                } else {
                    p
                };
                let buy = |strength| match method {
                    IceRemoval::DerezPerPower if p.counters.power >= strength => Some((0, 0)),
                    IceRemoval::Trash { .. } => crate::runner::removal(gate, strength, tool),
                    _ => None,
                };
                let ((price, tags), aid) = if let Some(terms) = buy(strength) {
                    (terms, None)
                } else if protected {
                    return None;
                } else {
                    self.rig()
                        .filter(|x| x.uid != p.uid && !spent.contains(&x.uid.as_str()))
                        .find_map(|x| {
                            Some((
                                buy(strength - crate::runner::reduction(x.live_text()?)?)?,
                                Some(x.uid.as_str()),
                            ))
                        })?
                };
                (price <= cash).then_some(Removal {
                    price,
                    tags,
                    uid: p.uid.as_str(),
                    aid,
                })
            })
            .min_by_key(|r| (r.price, r.tags, r.aid.is_some()))
    }

    fn covered_remote(&self, gate: &Seen, room: &Server, cash: i64, need: i64) -> bool {
        if need > 3
            || self.view.corp.deck == 0
            || self.removal_price(gate, room).is_some()
            || self.grip_answer_risk(gate, room) > 0.
        {
            return false;
        }
        let budget = cash - (2 * need - 3).max(0);
        let Some(cost) = printed(gate).and_then(|c| c.cost) else {
            return false;
        };
        if budget < i64::from(cost) {
            return false;
        }
        let guard = self.coverage_after(room, budget, Some(gate));
        guard.stop || guard.tax >= (self.view.runner.credits + 4) as f64
    }

    fn funded_existing(&self) -> bool {
        self.view.servers.iter().any(|s| {
            remote(s) && vacant(s) && !s.ice.is_empty() && self.guard(s, self.credits).stop
        })
    }

    /// Once committed to protecting the first install, the ice is no longer
    /// an available blank in HQ. Check the actual remaining sample.
    fn exposed_hq(&self, removed: &[&str], cash: i64, threshold: f64) -> bool {
        if self.opponent.is_none() {
            return false;
        }
        let draws = self.installed_accesses("hq") as usize;
        let win = self.hq_risk_without(removed, draws).win;
        if win < threshold || win <= self.hq_risk(None, draws).1 {
            return false;
        }
        let guard = self.guard(self.server("hq"), cash);
        !guard.stop && guard.tax <= (self.view.runner.credits + 3) as f64
    }

    fn recover_room(&self, target: &Seen, counters: i64, cash: i64, clicks: i64) -> Option<&str> {
        let (extra, income) = outside_hq(target).unwrap_or_default();
        let need = (left(target) - counters - extra).max(0);
        let budget = cash + income;
        if !self.blocks_same_turn_score(target) && need <= clicks.min(budget) {
            return Some("new");
        }
        if need > 3 || self.view.corp.deck == 0 {
            return None;
        }
        self.view
            .servers
            .iter()
            .filter(|s| remote(s) && vacant(s) && !s.ice.is_empty())
            .find(|s| {
                let guard = self.guard(s, budget);
                guard.stop && budget - guard.paid + clicks + 3 - need >= need
            })
            .map(|s| s.id.as_str())
    }

    fn best_install(&self, route: Route, cash: i64, clicks: i64) -> Option<(&Seen, Option<&Seen>)> {
        match route {
            Route::Recover(counters) => self
                .view
                .corp
                .discard
                .iter()
                .chain(self.hand.iter().filter(|p| outside_hq(p).is_some()))
                .filter(agenda)
                .filter(|p| self.recover_room(p, counters, cash, clicks).is_some())
                .min_by_key(|p| (left(p) - counters).max(0))
                .map(|p| (p, None)),
            Route::Delayed(counters) => {
                if clicks < 1 {
                    return None;
                }
                let room = Server {
                    id: "new".into(),
                    ..Default::default()
                };
                let ambush = self.hand.iter().any(|p| decoy_fee(p).is_some());
                self.hand
                    .iter()
                    .filter(agenda)
                    .filter(|a| left(a) > 3 || ambush)
                    .filter_map(|a| {
                        let gate = self.hand.iter().find(|g| {
                            printed(*g).is_some_and(|c| c.kind == Kind::Ice)
                                && self.covered_remote(g, &room, cash, (left(a) - counters).max(0))
                        })?;
                        Some((a, Some(gate)))
                    })
                    .max_by_key(|(a, _)| printed(*a).and_then(|c| c.points))
            }
        }
    }

    pub(super) fn protect_discard(&self, score: Option<&score::Line<'_>>) -> Option<usize> {
        let actions = &self.view.offers;
        if let Some(i) = actions.iter().position(|a| {
            a.kind == OfferKind::Play
                && legal(a)
                && rules(a).is_some_and(|d| {
                    d.ai.iter().any(|h| {
                matches!(h, Hint::PlayPoints(n) if near_win(&self.view.corp, i64::from(*n)))
            })
                })
        }) {
            return Some(i);
        }
        if !self.practice
            || self.opponent.is_none()
            || !near_win(&self.view.runner, self.archive_points(None))
        {
            return None;
        }
        // Moving the exposed prize out of Archives can be the defense.
        if let Some(i) = self
            .advanced_install()
            .filter(|i| matches!(self.install_route(&actions[*i]), Some(Route::Recover(_))))
        {
            return Some(i);
        }
        let site = self.server("archives");
        let after = self.credits
            - score
                .and_then(|line| {
                    self.hand
                        .iter()
                        .chain(self.view.servers.iter().flat_map(Server::root_contents))
                        .find(|p| p.uid == line.target)
                })
                .map_or(0, left);
        let wall = self.guard(site, after);
        if wall.stop {
            return None;
        }
        if self.guard(site, self.credits + self.clicks).stop {
            return actions
                .iter()
                .position(|a| a.kind == OfferKind::Credit && legal(a));
        }
        actions.iter().position(|a| {
            a.kind == OfferKind::Play
                && legal(a)
                && a.server.as_deref() == Some("archives")
                && self.hand.iter().any(|c| {
                    Some(&c.uid) == a.card.as_ref()
                        && printed(c).is_some_and(|f| f.kind == Kind::Ice)
                        && self
                            .coverage_after(site, self.credits - cost(a), Some(c))
                            .stop
                })
        })
    }

    /// Separate a score this turn from one facing an intervening breach.
    pub(super) fn advanced_prize(&self, i: usize) -> Option<(i64, bool, &Seen)> {
        let a = &self.view.offers[i];
        let route = self.install_route(a)?;
        let clicks = self.clicks - a.click_cost;
        let (target, guard) = self.best_install(route, self.credits - cost(a), clicks)?;
        let points = i64::from(printed(target)?.points?);
        let now = matches!(route, Route::Recover(n) if left(target)<=n) && guard.is_none();
        Some((points, now, target))
    }

    pub(super) fn advanced_install(&self) -> Option<usize> {
        if !self.practice || self.level == APPRENTICE {
            return None;
        }
        let actions = &self.view.offers;
        if let Some(room) = self
            .view
            .servers
            .iter()
            .find(|s| remote(s) && s.root_contents().any(agenda))
        {
            // The second install is complete. Spend the saved click on
            // the ice, even when another server is still undefended.
            if !room.ice.is_empty() {
                return None;
            }
            let target = room
                .root_contents()
                .find(|p| agenda(*p) && p.cannot_score && p.installed_this_turn)?;
            return actions.iter().position(|a| {
                a.kind == OfferKind::Play
                    && legal(a)
                    && a.server.as_deref() == Some(&room.id)
                    && self.hand.iter().any(|p| {
                        a.card.as_ref() == Some(&p.uid)
                            && printed(p).is_some_and(|f| f.kind == Kind::Ice)
                            && self.covered_remote(p, room, self.credits - cost(a), left(target))
                    })
            });
        }
        actions.iter().position(|a| {
            if a.kind != OfferKind::Play || !legal(a) {
                return false;
            }
            let Some(route) = self.install_route(a) else {
                return false;
            };
            if matches!(route, Route::Delayed(_)) && self.funded_existing() {
                return false;
            }
            let Some((target, guard)) =
                self.best_install(route, self.credits - cost(a), self.clicks - a.click_cost)
            else {
                return false;
            };
            if let Some(gate) = guard {
                let operation = a.card.as_deref().unwrap_or_default();
                // The initial score line cannot concede a guaranteed win.
                // Recheck the optional second install at the lower threshold.
                if self.exposed_hq(
                    &[operation, &target.uid, &gate.uid],
                    self.credits - cost(a),
                    1.,
                ) {
                    return false;
                }
            } else if self.opponent.is_some() {
                let remaining = self.archive_points(Some(&target.uid));
                let wins = matches!(route,Route::Recover(n) if left(target)<=n)
                    && printed(target)
                        .and_then(|p| p.points)
                        .is_some_and(|pts| near_win(&self.view.corp, pts.into()));
                if !wins
                    && near_win(&self.view.runner, remaining)
                    && !self
                        .guard(self.server("archives"), self.credits - cost(a))
                        .stop
                {
                    return false;
                }
            }
            true
        })
    }

    pub(super) fn installation_pick(&self) -> Option<usize> {
        if !self.practice || self.level == APPRENTICE {
            return None;
        }
        if let Some(i) = self.granted_guard().or_else(|| self.locked_pick()) {
            return Some(i);
        }
        // A free agenda install can complete a protected remote for the
        // next operation. Keep both the card and site choices in the same
        // funded plan, including its comparison with declining the install.
        if self.view.offers.iter().any(|a| {
            a.pick_purpose == Some(PickPurpose::Install)
                && legal(a)
                && self.remote_choice(a).is_some_and(|rank| rank > 0)
        }) {
            return None;
        }
        if let Some(i) = self.choose_install() {
            return Some(i);
        }
        let source = self.view.focus.as_ref()?;
        let actions = &self.view.offers;
        let decline = || {
            actions
                .iter()
                .position(|a| crate::choices::closes_selection(a) || a.kind == OfferKind::Continue)
        };
        // The focus is only a decision handle. Resolve its physical
        // installation against the authorized server before accepting.
        if outside_hq(source).is_some()
            && self
                .view
                .servers
                .iter()
                .flat_map(Server::root_contents)
                .any(|p| p.uid == source.uid && p.installed_this_turn)
        {
            return actions.iter().position(|a| a.answer == Some(true));
        }
        if self.view.corp.discard.iter().any(|p| p.uid == source.uid) && agenda(source) {
            use trace7_rules::observation::Interaction;
            return actions.iter().position(|a| {
                let Some(Interaction::AddCounters(n)) = a.interaction else {
                    return false;
                };
                let Some(room) =
                    self.recover_room(source, n.into(), self.credits - cost(a), self.clicks)
                else {
                    return false;
                };
                a.server.as_deref() == Some(room)
            });
        }
        let route = self.install_route(source)?;
        if !actions.iter().any(|a| {
            matches!(
                a.pick_purpose,
                Some(PickPurpose::Install | PickPurpose::Trash)
            )
        }) {
            return None;
        }
        if matches!(route, Route::Delayed(_))
            && self
                .view
                .servers
                .iter()
                .any(|s| s.root_contents().any(agenda))
        {
            let gate = self
                .hand
                .iter()
                .find(|p| printed(*p).is_some_and(|p| p.kind == Kind::Ice))?;
            return actions
                .iter()
                .enumerate()
                .filter_map(|(i, a)| {
                    let p = self.hand.iter().find(|p| Some(&p.uid) == a.card.as_ref())?;
                    if printed(p)?.kind != Kind::Asset
                        || self.exposed_hq(&[&gate.uid, &p.uid], self.credits, 0.5)
                    {
                        return None;
                    }
                    if decoy_fee(p).is_some_and(|f| f <= self.credits) {
                        Some((2, i))
                    } else if income(rules(p)?) && !printed(p)?.unique {
                        Some((1, i))
                    } else {
                        None
                    }
                })
                .max()
                .map(|(_, i)| i)
                .or_else(decline);
        }
        self.best_install(route, self.credits, self.clicks)
            .and_then(|(p, _)| actions.iter().position(|a| a.card.as_ref() == Some(&p.uid)))
            .or_else(decline)
    }

    pub(super) fn archive_points(&self, removed: Option<&str>) -> i64 {
        self.view
            .corp
            .discard
            .iter()
            .chain(self.server("archives").root_contents())
            .filter(|p| Some(p.uid.as_str()) != removed)
            .filter_map(|p| prizes::prize(p.id?, true))
            .sum::<usize>() as i64
    }
}
fn decoy_fee(card: &Seen) -> Option<i64> {
    let hit = rules(card)?.ambush(AccessSite::Installed)?;
    hit.grows().then_some(i64::from(hit.cost))
}
pub(super) fn vacant(s: &Server) -> bool {
    s.root_slots()
        .iter()
        .all(|p| printed(p).is_some_and(|f| f.kind == Kind::Upgrade))
}

fn outside_hq(card: &Seen) -> Option<(i64, i64)> {
    rules(card)?.outside_hq_reward()
}

impl Seat<'_> {
    pub(super) fn delayed_keep_value(&self, card: &Seen) -> Option<i64> {
        let Route::Delayed(counters) = self.install_route(card)? else {
            return None;
        };
        let ice = self
            .hand
            .iter()
            .any(|p| printed(p).is_some_and(|c| c.kind == Kind::Ice));
        let target = self.hand.iter().any(|p| agenda(p) && left(p) > counters);
        Some(if ice && target { -15 } else { 190 })
    }
}

impl Seat<'_> {
    /// An Archives install is a reason to delay recycling only when
    /// it leaves enough money and clicks to finish the target.
    pub(super) fn recover_next_turn(&self, source: &Seen) -> bool {
        let Some(Route::Recover(n)) = self.install_route(source) else {
            return false;
        };
        let Some(face) = printed(source) else {
            return false;
        };
        let clicks = 3 - source.print().map_or(1, play_clicks);
        let funds = self.credits - i64::from(face.cost.unwrap_or_default());
        self.view.corp.discard.iter().filter(agenda).any(|p| {
            let need = (left(p) - n).max(0);
            !self.blocks_same_turn_score(p) && need <= clicks && need <= funds
        })
    }
}
