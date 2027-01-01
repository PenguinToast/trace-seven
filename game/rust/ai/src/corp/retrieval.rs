//! Price the actual follow-up of a one-card search. A card moved to
//! HQ still costs its install or play click. Only an exposed offer or
//! the Corp's own remaining registration can supply an R&D target.
use super::*;
use trace7_rules::{
    cards::{
        CorpEffect, Orders, Origin,
        orders::{Filter, InstallPrice, Search},
    },
    observation::Interaction,
};

const FINISH: i64 = 140;
const WIN: i64 = 210;

#[derive(Clone, Copy, PartialEq)]
enum Fetch {
    Agenda,
    Deck,
    LockedAgenda,
    Recover,
    Install,
}
fn fetch(d: &Definition) -> Option<Fetch> {
    if matches!(
        d.install_order(false).and_then(|i| i.lead),
        Some(
            trace7_rules::cards::orders::InstallLead::SearchWithoutScoring(
                Search::Agenda | Search::RevealAgenda
            )
        )
    ) {
        return Some(Fetch::LockedAgenda);
    }
    // A lone counter-funded tutor has no placement competing for the
    // spent counter. Its click cost comes from the activated offer.
    let mut instruction = d.play;
    if let [ability] = d.abilities
        && matches!(ability.cost, trace7_rules::cards::Cost::Agenda(_))
        && matches!(
            ability.effects(),
            [Effect::Corp(CorpEffect::ToHq(
                Search::Reveal | Search::Deck
            ))]
        )
    {
        instruction = ability.effects();
    }
    match instruction {
        [Effect::Corp(CorpEffect::ToHq(Search::Reveal | Search::Deck))] => Some(Fetch::Deck),
        [Effect::Corp(CorpEffect::ToHq(Search::Agenda | Search::RevealAgenda))] => {
            Some(Fetch::Agenda)
        }
        [Effect::Corp(CorpEffect::ToHq(Search::Archives))] => Some(Fetch::Recover),
        [Effect::Corp(CorpEffect::Orders(Orders::InstallFrom(Origin::HandOrArchives)))] => {
            let i = d.install_order(false)?;
            (matches!(i.filter, Filter::Any)
                && i.after.is_none()
                && matches!(i.price, InstallPrice::WaiveCredits))
            .then_some(Fetch::Install)
        }
        _ => None,
    }
}

impl Seat<'_> {
    pub(super) fn scoring_rooms(&self) -> impl Iterator<Item = &Server> {
        let rooms = self.view.servers.iter().filter(|s| remote(s));
        let room_count = rooms.clone().count();
        let full = self
            .view
            .corp
            .active_identity
            .and_then(definition)
            .is_some_and(|d| {
                d.modifiers.iter().any(
                    |m| matches!(m,Modifier::RemoteLimit(limit) if room_count>=usize::from(*limit)),
                )
            });
        rooms
            .filter(|s| install::vacant(s))
            .chain((!full).then(|| self.server("new")))
    }

    /// Both the planning and the destination menu price the same score.
    fn fetched_score(
        &self,
        id: PrintId,
        site: &Server,
        from: Fetch,
        fee: i64,
        first: usize,
    ) -> i64 {
        if !remote(site) || !install::vacant(site) {
            return 0;
        }
        let direct = from == Fetch::Install;
        let (extra, income) = if direct {
            definition(id)
                .and_then(Definition::outside_hq_reward)
                .unwrap_or_default()
        } else {
            (0, 0)
        };
        let cash = self.credits - fee + income;
        let locked = from == Fetch::LockedAgenda;
        let clicks = self.clicks - i64::from(!direct && !locked);
        if cash < 0 || id.card().advancement.is_none() {
            return 0;
        }
        let points = i64::from(id.card().points.unwrap_or_default());
        let remaining = self.view.corp.deck
            - i64::from(matches!(
                from,
                Fetch::Agenda | Fetch::Deck | Fetch::LockedAgenda
            ));
        let wins = near_win(&self.view.corp, points);
        let mut p = Seen {
            id: Some(id),
            advancement: Some(self.estimated_requirement(id, 0)),
            ..Default::default()
        };
        if !wins && remaining <= schedule::mandatory_draw(&p) {
            return 0;
        }
        let need = (self.staging_need(Some(id), id.card(), site) - extra).max(0);
        p.counters.advancement = extra;
        let mut held = self.hand.to_vec();
        if !direct {
            held.push(p.clone());
        }
        let ready = Seat {
            hand: &held,
            credits: cash,
            estimates: Default::default(),
            new_server: Server::default(),
            ..*self
        };
        if !locked
            && clicks >= 0
            && let Some(wins) = ready.score_after(&p, site, first, !direct)
        {
            return if wins { WIN } else { FINISH + points };
        }
        if from == Fetch::Deck {
            return 0;
        }
        // A search on the last click can prepare a score from hand.
        // Keep the card through discard and price an actual defense of
        // HQ. Don't count unknown draws or the same rez money twice.
        if !direct
            && !locked
            && self.clicks == 0
            && remaining > schedule::mandatory_draw(&p)
            && !self.hand.iter().any(agenda)
            && (held.len() as i64) <= self.view.corp.limit
        {
            let hq = self.server("hq");
            let wall = ready.guard(hq, cash);
            if wall.stop && self.reveal_risk(hq, defense::Layer::Current, cash, 0, &p) < 1. / 3. {
                let future = Seat {
                    credits: cash - wall.paid,
                    clicks: 3,
                    estimates: Default::default(),
                    new_server: Server::default(),
                    ..ready
                };
                if let Some(win) = future.score_after(&p, site, first, true) {
                    return if win { 98 } else { 76 + points };
                }
            }
        }
        // Avoid tutoring another exposed prize just to fill a slot in HQ.
        // Stage a single funded score where the public rig cannot pass.
        let early = (need - 3).max(0);
        if remaining <= 0
            || self.hand.iter().any(agenda)
            || locked
                && self
                    .view
                    .servers
                    .iter()
                    .any(|s| s.root_contents().any(agenda))
            || site.ice.is_empty()
            || early > clicks.min(cash)
        {
            return 0;
        }
        let guard = self.guard(site, cash - early);
        if !guard.stop
            || cash - guard.paid < need
            || self.reveal_risk(site, defense::Layer::Current, cash - early, 0, &p) >= 1. / 3.
        {
            return 0;
        }
        78 + 3 * points
    }

    /// Reversing the search also works. The agenda may already be in
    /// HQ, with the missing acceleration in Archives. Ask for the
    /// same score both with and without that card. Equal follow-ups
    /// are no reason to spend the recovery.
    fn returned_accelerator(&self, id: PrintId, first: usize) -> i64 {
        if !self.hand.iter().any(agenda)
            && !self
                .view
                .servers
                .iter()
                .any(|s| s.root_contents().any(agenda))
        {
            return 0;
        }
        let mut held = self.hand.to_vec();
        held.push(Seen {
            id: Some(id),
            ..Default::default()
        });
        let ready = Seat {
            hand: &held,
            estimates: Default::default(),
            new_server: Server::default(),
            ..*self
        };
        self.acceleration_value(&ready, Some(first))
    }

    /// Compare retrieving or retaining one physical copy against
    /// scoring the same agenda without it. At cleanup evaluate the
    /// next turn, when today's installations are old enough to target.
    pub(super) fn acceleration_value(&self, ready: &Seat<'_>, retrieval: Option<usize>) -> i64 {
        let next_turn = retrieval.is_none();
        let first = retrieval.unwrap_or_default();
        let mut best = 0;
        let held_targets = self
            .hand
            .iter()
            .filter(agenda)
            .flat_map(|p| self.scoring_rooms().map(move |room| (p, room, true)));
        let staged = self.view.servers.iter().flat_map(|room| {
            room.root_contents()
                .filter(agenda)
                .map(move |p| (p, room, false))
        });
        for (p, room, install) in held_targets.chain(staged) {
            let mut older;
            let p = if next_turn && !install && p.installed_this_turn {
                older = p.clone();
                older.installed_this_turn = false;
                &older
            } else {
                p
            };
            if let Some(wins) = ready.score_after(p, room, first, install)
                && self.score_after(p, room, first, install) < Some(wins)
                && !(next_turn
                    && install
                    && self.scoring_rooms().any(|other| {
                        other.id != room.id && self.score_after(p, other, first, true) >= Some(wins)
                    }))
            {
                if wins {
                    return WIN;
                }
                best = best.max(FINISH + printed(p).and_then(|c| c.points).map_or(0, i64::from));
            }
        }
        best
    }

    /// A searched win can supersede a lower immediate score. Other
    /// improvements wait for any live win or defense of Archives.
    pub(super) fn retrieved_finish(&self) -> Option<plans::Award> {
        if self.level != ARCHITECT {
            return None;
        }
        self.view
            .offers
            .iter()
            .enumerate()
            .filter(|(_, a)| {
                legal(a)
                    && match a.kind {
                        OfferKind::Play => printed(*a).is_some_and(|c| c.kind == Kind::Operation),
                        OfferKind::Ability => {
                            printed(*a).is_some_and(|c| c.kind == Kind::Agenda)
                                && a.direct_ability().is_some_and(|b| {
                                    matches!(b.cost, trace7_rules::cards::Cost::Agenda(_))
                                })
                        }
                        _ => false,
                    }
            })
            .filter_map(|(i, a)| Some((i, self.retrieval_rank(a, rules(a)?)?)))
            .filter(|(_, rank)| *rank >= FINISH)
            .rev()
            .max_by_key(|(_, rank)| *rank)
            .map(|(i, rank)| {
                plans::Award::score(
                    i,
                    if rank == WIN {
                        self.view.corp.goal - self.view.corp.points
                    } else {
                        rank - FINISH
                    },
                    rank == WIN,
                )
            })
    }

    fn fetched_value(
        &self,
        from: Fetch,
        id: PrintId,
        menu: Option<&Offer>,
        search_fee: i64,
        effort: i64,
        first: usize,
    ) -> i64 {
        match id.card().kind {
            Kind::Agenda => {
                if let Some(Interaction::InstallSites(sites)) =
                    menu.and_then(|a| a.interaction.as_ref())
                {
                    return sites
                        .iter()
                        .map(|(name, fee)| {
                            self.fetched_score(id, self.server(name), from, (*fee).into(), first)
                        })
                        .max()
                        .unwrap_or_default();
                }
                self.scoring_rooms()
                    .map(|room| self.fetched_score(id, room, from, 0, first))
                    .max()
                    .unwrap_or_default()
            }
            Kind::Asset | Kind::Upgrade | Kind::Ice if from == Fetch::Install => {
                // A waived install can rebuild a trashed engine or guard.
                // Reuse the actual granted-install quote at both pickers.
                // A copy already in HQ is a cheaper ordinary action.
                if self.hand.iter().any(|p| p.id == Some(id))
                    || self
                        .view
                        .servers
                        .iter()
                        .flat_map(Server::root_contents)
                        .any(|p| p.id == Some(id) && id.card().unique)
                {
                    return 0;
                }
                let Some(card) = self.view.corp.discard.iter().find(|p| p.id == Some(id)) else {
                    return 0;
                };
                let grade = |name: &str, price: i64| {
                    let site = self.server(name);
                    if id.card().kind == Kind::Asset && (!remote(site) || !install::vacant(site))
                        || price + defense::fee(card) > self.credits + self.clicks
                    {
                        return 0;
                    }
                    let value = self.install_value(card, name, price).unwrap_or_default();
                    // Compare with the lost actions. Keep a real scoring
                    // finish above even a high-value development target.
                    ((10. * value).round() as i64 - 12 * (effort - 1).max(0) - 4 * search_fee)
                        .clamp(0, 88)
                };
                if let Some(Interaction::InstallSites(sites)) =
                    menu.and_then(|a| a.interaction.as_ref())
                {
                    sites
                        .iter()
                        .map(|(name, fee)| grade(name, (*fee).into()))
                        .max()
                        .unwrap_or_default()
                } else {
                    self.view
                        .servers
                        .iter()
                        .map(|s| grade(&s.id, 0))
                        .chain(
                            self.scoring_rooms()
                                .filter(|s| s.id.is_empty() || s.id == "new")
                                .map(|_| grade("new", 0)),
                        )
                        .max()
                        .unwrap_or_default()
                }
            }
            Kind::Operation if matches!(from, Fetch::Recover | Fetch::Deck) => {
                let Some(d) = definition(id) else { return 0 };
                if self.clicks < play_clicks(id)
                    || d.has_play_restrictions()
                    || !d.pay_extra.is_empty()
                {
                    return 0;
                }
                let price = i64::from(id.card().cost.unwrap_or_default());
                let score = self.returned_accelerator(id, first);
                if from == Fetch::Deck {
                    return if self.view.corp.deck > 1 || score == WIN {
                        score
                    } else {
                        0
                    };
                }
                if score > 0 {
                    return score;
                }
                if self.credits < price || self.hand.iter().any(|p| p.id == Some(id)) {
                    return 0;
                }
                let play = Offer {
                    id: Some(id),
                    kind: OfferKind::Play,
                    credit_cost: price,
                    ..Default::default()
                };
                let terms = self.operation_income(&play, d);
                if terms.lose_click
                    || terms.draw >= self.view.corp.deck
                    || id.card().has_subtype("terminal")
                {
                    return 0;
                }
                // A transaction drawing cards can match basic credits
                // and still save draw clicks. Price only room in HQ.
                let room = (self.view.corp.limit - self.hand.len() as i64).max(0);
                let draws = terms.draw.min(room);
                let net = terms.credits - price - search_fee;
                let excess = net + draws - effort - play_clicks(id);
                if net > 0 && excess > 0 {
                    self.net_income_priority(1 + excess).min(77)
                } else {
                    0
                }
            }
            _ => 0,
        }
    }

    pub(super) fn retrieval_rank(&self, a: &Offer, d: &Definition) -> Option<i64> {
        if self.level != ARCHITECT {
            return None;
        }
        let from = fetch(d)?;
        let first = self.view.offers.iter().position(|b| {
            b.kind == a.kind && b.card == a.card && b.ability_id == a.ability_id && legal(b)
        })?;
        let effort = a.click_cost.max(i64::from(a.kind == OfferKind::Play));
        let hand: Vec<_> = self
            .hand
            .iter()
            .filter(|p| Some(&p.uid) != a.card.as_ref())
            .cloned()
            .collect();
        let next = Seat {
            hand: &hand,
            credits: self.credits - cost(a),
            clicks: self.clicks - effort,
            estimates: Default::default(),
            new_server: Server::default(),
            ..*self
        };
        let rank = |id| next.fetched_value(from, id, None, cost(a), effort, first);
        Some(
            match from {
                Fetch::Agenda | Fetch::Deck | Fetch::LockedAgenda => self
                    .remaining_corp_deck()
                    .and_then(|l| l.keys().copied().map(rank).max()),
                _ => self
                    .view
                    .corp
                    .discard
                    .iter()
                    .filter_map(|p| p.id)
                    .map(rank)
                    .max(),
            }
            .unwrap_or_default(),
        )
        .filter(|&rank| from != Fetch::Deck || rank >= FINISH)
    }

    pub(super) fn retrieval_pick(&self) -> Option<usize> {
        if self.level != ARCHITECT {
            return None;
        }
        let f = self.view.focus.as_ref()?;
        if matches!(
            rules(f)
                .and_then(|d| d.install_order(false))
                .and_then(|s| s.lead),
            Some(trace7_rules::cards::orders::InstallLead::FundAndDraw(..))
        ) && self.view.offers.iter().all(|a| a.amount.is_some())
        {
            // Draw before the install, leaving at least the compulsory card.
            let room = (self.view.corp.limit - self.hand.len() as i64 + 1).max(0);
            return self
                .view
                .offers
                .iter()
                .enumerate()
                .filter_map(|(i, a)| {
                    let n = a.amount?;
                    (legal(a) && n <= room && n <= (self.view.corp.deck - 1).max(0))
                        .then_some((n, i))
                })
                .max()
                .map(|(_, i)| i);
        }
        let offered = || {
            self.view
                .offers
                .iter()
                .enumerate()
                .filter(|(_, a)| legal(a))
        };
        // A waived Archives installation is a two-part choice. Keep the
        // room that made the score feasible when it is offered separately.
        if agenda(f) && self.view.corp.discard.iter().any(|p| p.uid == f.uid) {
            return offered()
                .filter(|(_, a)| {
                    a.pick_purpose == Some(PickPurpose::Install) && a.interaction.is_none()
                })
                .filter_map(|(i, a)| {
                    Some((
                        i,
                        self.fetched_score(
                            f.id?,
                            self.server(a.server.as_deref()?),
                            Fetch::Install,
                            cost(a),
                            i,
                        ),
                    ))
                })
                .filter(|(_, rank)| *rank > 0)
                .rev()
                .max_by_key(|(_, r)| *r)
                .map(|(i, _)| i);
        }
        let source = f.id?;
        let from = fetch(definition(source)?)?;
        offered()
            .filter(|(_, a)| a.kind == OfferKind::Select && !a.unselect)
            .filter(|(_, a)| {
                from != Fetch::Install
                    || self
                        .view
                        .corp
                        .discard
                        .iter()
                        .any(|p| Some(&p.uid) == a.card.as_ref())
            })
            .filter_map(|(i, a)| {
                Some((
                    i,
                    self.fetched_value(
                        from,
                        a.id?,
                        Some(a),
                        i64::from(source.card().cost.unwrap_or_default()),
                        play_clicks(source),
                        i,
                    ),
                ))
            })
            .filter(|(_, rank)| *rank > 0)
            .rev()
            .max_by_key(|(_, r)| *r)
            .map(|(i, _)| i)
    }
}
