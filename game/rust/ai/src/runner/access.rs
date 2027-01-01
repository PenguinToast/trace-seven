//! Quotes use the balances at access. Spend expiring money before
//! recurring credits, and recurring credits before the ordinary pool.
use super::*;
use prizes::SiteTax;
use trace7_rules::observation::TrashSite;

#[derive(Default, Clone, Copy)]
pub(super) struct Funding {
    pub cash: i64,
    pub temporary: i64,
    pub restricted_spent: i64,
    /// The first trash is a turn allowance even across different servers.
    pub trashed: bool,
    pub cards: i64,
}

impl Funding {
    /// Ordinary run payments expire temporary credits first. A trash
    /// payment has its own additional set of eligible accounts.
    fn pay(mut self, credits: i64) -> Option<Self> {
        let temporary = credits.min(self.temporary);
        self.temporary -= temporary;
        self.cash -= credits - temporary;
        (self.cash >= 0).then_some(self)
    }

    pub(super) fn budget(self, clicks: i64) -> planning::Spend {
        planning::Spend {
            credits: self.cash + self.temporary,
            clicks,
            cards: self.cards,
        }
    }
}

/// Cash and grip at access. The fee includes any pool credits reserved
/// for prevention. Only the uncovered hits are charged to grip.
pub(crate) struct TrashQuote {
    pub cash: i64,
    pub fee: i64,
    pub grip: i64,
    pub committed: i64,
    pub hits: i64,
    pub left: i64,
}

/// Observers can mix net and meat damage. Keep the type until we know
/// which credits remain after buying the card.
#[derive(Clone, Copy, Default)]
pub(super) struct TrashHits {
    pub points: i64,
    net: i64,
}

impl TrashHits {
    pub(super) fn observe(&mut self, id: PrintId, first: bool) {
        use trace7_rules::cards::{Event, effects};
        self.record(effects(id, Event::CorpCardTrashedByRunner));
        if first {
            self.record(effects(id, Event::FirstInstalledCorpTrash));
        }
    }

    fn departure(&mut self, card: &Seen) {
        use trace7_rules::cards::{Event, effects};
        if card.rezzed
            && !card.suppressed
            && let Some(id) = card.id
        {
            self.record(effects(id, Event::InstalledTrashedByRunner));
        }
    }

    fn record(&mut self, effects: impl Iterator<Item = Effect>) {
        for effect in effects {
            if let Effect::Damage(kind, n) = effect {
                self.points += i64::from(n);
                if kind == trace7_rules::cards::behavior::Damage::Net {
                    self.net += i64::from(n);
                }
            }
        }
    }
}

impl Seat<'_> {
    pub(crate) fn steal_once(&self, archives: bool) -> bool {
        trace7_rules::observation::StealLimits::limited(self.view.corp.active_identity, archives)
    }

    /// A basic attack that needs no passage. Success income can fund
    /// removal; expiring credits cannot defend us on the Corp's turn.
    pub(super) fn open_arrival(&self, site: &Server, a: &Offer) -> Option<Funding> {
        if !site.ice.is_empty() {
            return None;
        }
        let dest = &site.id;
        let (draw, income) = if self.arrival_succeeds(dest) {
            let (draw, cash) = self.first_success_bonus();
            (
                draw.min(self.view.runner.deck),
                cash + self.successful_run_income(dest)
                    + self.identity_income(dest)
                    + self.designated_income(dest),
            )
        } else {
            (0, 0)
        };
        let funds = Funding {
            cash: self.credits - cost(a) + income,
            cards: self.hand.len() as i64 + draw,
            temporary: self.view.corp.bad_pub,
            ..Default::default()
        };
        self.enter_root(site, funds)
    }

    pub(super) fn safe_removal(
        &self,
        site: &Server,
        a: &Offer,
        p: &Seen,
        funds: Funding,
        after: Funding,
    ) -> bool {
        let draw = funds.cards - self.hand.len() as i64;
        !self.arrival_succeeds(&site.id)
            || self.opponent.is_none()
            || !self.withdraw_for_reply(
                site,
                after.cards,
                after.cash,
                self.clicks - a.click_cost.max(1),
                self.view.runner.deck - draw,
                || self.winning_access_trigger(p),
            )
    }

    /// Price one installation before considering its trash or steal.
    /// Bad publicity can pay either bill once, and restricted trash
    /// credits cannot pay the earlier fee.
    pub(super) fn enter_root(&self, site: &Server, funds: Funding) -> Option<Funding> {
        funds.pay(self.root_entry_fee(site))
    }

    /// A covered upgrade cannot earn agenda points. Reaching and
    /// removing it can still open the room for a later contest. Use
    /// the live trash valuation on each feasible unlocated copy.
    /// Arrival alone proves no spare clicks, so fund tolls in cash.
    pub(super) fn upgrade_removal(&self, site: &Server, p: &Seen, arrival: Funding) -> Option<i64> {
        let list = self.opponent?;
        let funds = self.enter_root(site, arrival)?;
        let mut candidate = p.clone();
        let (mut total, mut value) = (0, 0);
        for &id in list.keys().filter(|id| id.card().kind == Kind::Upgrade) {
            if definition(id).is_some_and(|d| {
                d.modifiers.iter().any(|m| {
                    matches!(
                        m,
                        Modifier::CentralOnly
                            | Modifier::HqOnly
                            | Modifier::RdOnly
                            | Modifier::HqOrRdOnly
                    )
                })
            }) {
                continue;
            }
            let n = self.memory.knowledge.unlocated(list, id)? as i64;
            if n == 0 {
                continue;
            }
            total += n;
            candidate.seen_id = Some(id);
            let mut after = funds;
            if !p.suppressed
                && self.view.corp.credits >= i64::from(id.card().cost.unwrap_or_default())
                && let Some((fee, _)) = crate::tolls::approach_toll(id)
            {
                let grant = fee.min(after.temporary);
                after.temporary -= grant;
                after.cash -= fee - grant;
            }
            if after.cash >= 0
                && let Some(cost) = self.root_investment(&candidate, after)
            {
                let bid = self.removal_reward(&candidate) - cost - 58 * (arrival.cash - after.cash);
                value += n * bid.max(0);
            }
        }
        value.checked_div(total)
    }

    pub(crate) fn trash_price(&self, card: &Seen, id: PrintId, installed: bool) -> Option<i64> {
        if installed {
            self.trash_at(id, TrashSite::Installed(card))
        } else {
            self.pile_trash_price(id)
        }
    }

    pub(crate) fn projected_trash_price(&self, id: PrintId, room: Option<&Server>) -> Option<i64> {
        self.trash_at(id, TrashSite::Root(room))
    }

    pub(crate) fn pile_trash_price(&self, id: PrintId) -> Option<i64> {
        self.trash_at(id, TrashSite::Pile)
    }

    fn trash_at(&self, id: PrintId, site: TrashSite<'_>) -> Option<i64> {
        if self.steal_window().protects_copies(id) {
            return None;
        }
        // A live quote is exact for this copy while the rig and timing
        // still match. A projected installation can change its discounts.
        if let TrashSite::Installed(card) = site
            && let Some(fee) = card.trash_cost
            && card.print() == Some(id)
            && self.projected_install.is_none()
            && self.retired.is_none()
            && self.spent_rig.is_empty()
            && self.access_scope.current_run()
            && (self.view.run.is_some() || !self.view.runner.passage.first_action_run)
        {
            return Some(i64::from(fee));
        }
        self.view
            .projected_trash_cost(id, site, self.access_scope, self.rig())
            .map(i64::from)
    }

    /// The first trash can replenish the pool for the next access, but
    /// only once the current payment and the decision to trash succeeded.
    fn after_trash(&self, mut funds: Funding) -> Funding {
        use trace7_rules::cards::{Event, effects};
        if !funds.trashed
            && (!self.view.runner.passage.trashed_corp
                || self.access_scope == AccessScope::NextRunnerTurn)
        {
            funds.cash += self
                .runner_texts()
                .flat_map(|id| effects(id, Event::FirstCorpCardTrashedByRunner))
                .filter_map(|effect| match effect {
                    Effect::Gain(n) => Some(i64::from(n)),
                    _ => None,
                })
                .sum::<i64>();
        }
        funds.trashed = true;
        funds
    }

    /// The access menu spends a tool for income or protection. A card
    /// already spent this turn (or out of charges) is no alternative.
    pub(super) fn tool_trash(&self, target: &Seen, funds: Funding) -> Option<Funding> {
        if target.trash_blocked {
            return None;
        }
        let extra = Self::trash_grip(target);
        self.rig().find_map(|p| {
            let cost = p.access_tool_grip?;
            let (hits, prevention) = self.trash_loss(target, true, funds.cash);
            if !self.safe_trash_payment(
                funds.cards,
                cost,
                extra,
                self.damage_on_own_trash(target).min(hits),
                true,
            ) {
                return None;
            }
            let quote = TrashQuote {
                grip: funds.cards,
                committed: i64::from(cost) + extra,
                hits,
                cash: funds.cash,
                fee: prevention,
                left: self.clicks - i64::from(self.view.run.is_none()),
            };
            let value = self.checked_trash(target, true, &quote).unwrap_or_else(|| {
                let denial = self
                    .view
                    .servers
                    .iter()
                    .find(|s| s.root_contents().any(|root| root.uid == target.uid))
                    .map_or(0., |s| self.remote_denial(s, target));
                let draw = rules(p).map_or(0, Self::trash_tool_draw);
                self.tool_score(target, true, prevention, cost, draw, denial)
            });
            (value > 75).then(|| {
                self.after_trash(Funding {
                    cards: funds.cards - quote.committed - hits,
                    cash: funds.cash - prevention,
                    ..funds
                })
            })
        })
    }

    /// An exposed threat can repay the credit and click cost of a
    /// charge or dedicated account on its first use.
    pub(super) fn access_tool_install(&self, tool: PrintId, price: i64) -> i64 {
        if self.rig().any(|p| p.access_tool_grip == Some(0)) {
            return 0;
        }
        let Some(def) = definition(tool) else {
            return 0;
        };
        let draw = Self::trash_tool_draw(def);
        let reusable = def.modifiers.contains(&Modifier::AccessTrashWithVirus);
        let mut held = self.hand.to_vec();
        let index = held.iter().position(|p| p.id == Some(tool));
        let mut installed = index.map_or_else(
            || Seen {
                id: Some(tool),
                ..Default::default()
            },
            |i| held.remove(i),
        );
        let credit = accounts::trash_endowment(tool, def);
        if credit > 0 {
            installed.counters.credit = credit;
        } else {
            installed.access_tool_grip = Some(0);
        }
        let ready = Seat {
            hand: &held,
            projected_install: Some(&installed),
            credits: self.credits - price,
            clicks: self.clicks - 1,
            estimates: Default::default(),
            new_server: Server::default(),
            ..*self
        };
        let mut value = 0;
        for site in &self.view.servers {
            let (cash, extra) = runs::entry_fees(self.view, site, true, true);
            if !site.ice.is_empty()
                || self.credits < price + cash
                || self.breach_reward(&site.id).is_some()
            {
                continue;
            }
            if reusable
                && (site.id == "rd" && self.view.corp.deck > 1
                    || site.id == "hq" && self.view.corp.hand_size > 0)
            {
                // Repeatable charges can renew access after a miss.
                // The draw tool trashes itself. Upgrade its ordinary
                // install bid only for a specific denial below.
                value = value.max(self.priced(66, price));
            }
            if self.clicks < 2 + extra {
                continue;
            }
            if credit > 0 {
                if self.sponsored_removal(&ready, site, price) {
                    value = value.max(ready.run(&site.id, cash).min(85));
                }
                continue;
            }
            for card in site.root_contents() {
                let Some(id) = card.print() else { continue };
                let Some(fee) = self.trash_price(card, id, true) else {
                    continue;
                };
                if card.trash_blocked
                    || fee - self.trash_credits(id, true) - self.view.corp.bad_pub <= price + 1
                {
                    continue;
                }
                let grip = self.hand.len() as i64
                    - 1
                    - self.single_access_damage(
                        id,
                        AccessSite::Installed,
                        card.counters.advancement,
                    )
                    - Self::trash_grip(card);
                if grip < 0 {
                    continue;
                }
                let bid = ready.tactical_trash(card, true, grip).unwrap_or_else(|| {
                    self.tool_score(card, true, 0, 0, draw, self.remote_denial(site, card))
                });
                if bid > 75 {
                    // Buying a charge still needs a worthwhile run.
                    // Reprice the lane with the tool and remaining bank,
                    // so a high printed fee alone cannot force setup.
                    value = value.max(ready.run(&site.id, cash).min(85));
                }
            }
        }
        value
    }

    /// Would a reachable trash use enough of the new account to
    /// repay the purchase? Check entry fees before any trash subsidy.
    fn sponsored_removal(&self, ready: &Seat<'_>, site: &Server, price: i64) -> bool {
        let run = self.view.offers.iter().find(|a| {
            a.kind == OfferKind::Run && !a.early_answer && a.server.as_deref() == Some(&site.id)
        });
        let Some(funds) = run.and_then(|a| ready.open_arrival(site, a)) else {
            return false;
        };
        site.root_contents().filter(|p| !p.trash_blocked).any(|p| {
            let Some(id) = p
                .print()
                .or_else(|| self.memory.knowledge.known_root(&p.uid))
            else {
                return false;
            };
            let mut card = p.clone();
            card.id = Some(id);
            let Some(fee) = ready.trash_price(&card, id, true) else {
                return false;
            };
            let before = self.trash_credits(id, true);
            let saving =
                (ready.trash_credits(id, true) - before).min(fee - funds.temporary - before);
            saving > price && ready.root_investment(&card, funds).is_some()
        })
    }

    pub(super) fn trash_tool_draw(d: &Definition) -> u8 {
        d.modifiers
            .iter()
            .find_map(|m| match m {
                Modifier::TrashToAccessTrashDraw(n) => Some(*n),
                _ => None,
            })
            .unwrap_or(0)
    }

    fn trash_grip(target: &Seen) -> i64 {
        if !target.rezzed || target.suppressed {
            return 0;
        }
        rules(target)
            .and_then(|d| {
                d.modifiers.iter().find_map(|m| match m {
                    Modifier::TrashGrip(n) => Some(i64::from(*n)),
                    _ => None,
                })
            })
            .unwrap_or_default()
    }

    /// The same success, entry and purchase quotes apply on the last
    /// breaker payment. A restricted charge can unlock a theft, a
    /// removal, or a defense without changing the encounter itself.
    pub(crate) fn needs_pool_after_break(&self, site: &Server, price: i64) -> bool {
        let Some(budget) = self.success_budget(self.hand.len() as i64) else {
            return false;
        };
        let funds = budget.funds;
        let total = funds.cash + funds.temporary;
        if self.spends_response_defense(funds.cards, budget.bank, price, 0)
            || self.known_steal_cost(site).is_some_and(|bill| {
                bill.clicks == 0
                    && bill.cards <= funds.cards
                    && total >= bill.credits
                    && total - price < bill.credits
            })
        {
            return true;
        }
        let buy = |card: &Seen, cost: i64| {
            let paid = Funding {
                cash: funds.cash - cost,
                ..funds
            };
            self.enter_root(site, paid)
                .and_then(|arrived| self.purchase(card, true, true, arrived))
                .is_some()
        };
        site.root_contents().any(|p| {
            let mut card = p.clone();
            card.id = p
                .print()
                .or_else(|| self.memory.knowledge.known_root(&p.uid));
            buy(&card, 0) && !buy(&card, price)
        })
    }

    /// A discretionary payment should leave a defense against the next
    /// Corp turn. Run money and restricted credits have already been
    /// removed from the quoted cost. Include the remaining recovery clicks.
    pub(crate) fn spends_response_defense(
        &self,
        grip: i64,
        cash: i64,
        fee: i64,
        left: i64,
    ) -> bool {
        if self.level != ARCHITECT || self.opponent.is_none() || fee <= 0 {
            return false;
        }
        let r = &self.view.runner;
        let threat = r.points.max(self.view.corp.points);
        let safe = |money| self.can_recover(grip, money, left.max(0), r.deck, threat, false);
        !safe(cash - fee) && safe(cash)
    }

    /// Protect the same recovery line at an optional trash and an optional
    /// steal. Reprice the reply without the departing card only when the
    /// loss of money or grip would otherwise change the answer.
    pub(crate) fn checked_trash(
        &self,
        card: &Seen,
        installed: bool,
        q: &TrashQuote,
    ) -> Option<i64> {
        let held = q.grip - q.committed;
        let chosen = self.trash_consequences(card, installed, held, q.hits);
        if self.level != ARCHITECT || self.finale() || chosen.is_some_and(|n| n <= 75 || n >= 400) {
            return chosen;
        }
        let grip = held - q.hits;
        let cash = q.cash - q.fee;
        let left = q.left.max(0);
        let guard = q.fee > 0
            && self
                .rig()
                .any(|p| rules(p).is_some_and(|d| d.prevention.is_some()));
        // Visible start-of-turn damage can exhaust prevention even
        // without the opposing list. Only speculate about cards in a
        // registered deck when that list was actually supplied.
        let net = (grip < q.grip || guard)
            && self.net_uncovered(grip, cash, left)
            && !self.net_uncovered(q.grip, q.cash, left);
        let response = chosen.is_none() && self.spends_response_defense(grip, q.cash, q.fee, left);
        // A paid trash can also remove a compulsory clear that the
        // approach already counted. Reprice the very same reply with
        // this particular copy missing, retaining other live copies.
        let loses_clear =
            installed && self.view.runner.tags > 0 && Self::start_tag_removal(card) > 0;
        if !net && !response && !loses_clear {
            return chosen;
        }
        if !installed || !card.rezzed {
            return Some(-1);
        }
        let mut view = self.view.clone();
        for site in &mut view.servers {
            if site.remove_root_installation(&card.uid) {
                break;
            }
        }
        let after = Seat {
            view: &view,
            estimates: Default::default(),
            new_server: Default::default(),
            ..*self
        };
        if loses_clear {
            let survives = |s: &Seat<'_>, cash, grip| {
                let mut wallet = s.balances();
                wallet.cash = cash;
                wallet.grip = grip;
                wallet.clicks = left;
                s.reply_reachable(
                    wallet,
                    0,
                    0,
                    s.exposed_to_response(),
                    s.steal_threat(),
                    false,
                )
            };
            if !survives(&after, cash, grip) && survives(self, q.cash, q.grip) {
                return Some(-1);
            }
        }
        if net && after.net_uncovered(grip, cash, left)
            || response
                && !after.can_recover(
                    grip,
                    cash,
                    left,
                    view.runner.deck,
                    view.corp.points.max(view.runner.points),
                    false,
                )
        {
            Some(-1)
        } else {
            chosen
        }
    }

    /// Use the same economic and score-denial test before and during access.
    fn would_trash(&self, card: &Seen, installed: bool, q: &TrashQuote) -> bool {
        if let Some(priority) = self.checked_trash(card, installed, q) {
            return priority > 75;
        }
        let fee = q.fee;
        let cash = q.cash;
        let value = self.trash_value(card, installed);
        if self.trash_score(value, fee, cash) > 75 {
            return true;
        }
        installed
            && self
                .view
                .servers
                .iter()
                .find(|s| s.root_contents().any(|p| p.uid == card.uid))
                .is_some_and(|site| {
                    self.denial_score(value, fee, cash, self.remote_denial(site, card)) > 75
                })
    }
    pub(super) fn purchase(
        &self,
        card: &Seen,
        installed: bool,
        forced: bool,
        funds: Funding,
    ) -> Option<Funding> {
        self.purchase_on(
            card,
            installed,
            forced,
            funds,
            Trashes::default(),
            self.clicks - i64::from(self.view.run.is_none()),
        )
    }

    fn purchase_on(
        &self,
        card: &Seen,
        installed: bool,
        forced: bool,
        funds: Funding,
        prior: Trashes,
        left: i64,
    ) -> Option<Funding> {
        if installed && card.trash_blocked {
            return None;
        }
        let id = card.print()?;
        let price = self.trash_price(card, id, installed)?;
        let extra = if installed { Self::trash_grip(card) } else { 0 };
        let temporary = price.min(funds.temporary);
        let restricted = (price - temporary)
            .min((self.trash_credits(id, installed) - funds.restricted_spent).max(0));
        let pool = price - temporary - restricted;
        let (hits, prevention) = prior.loss(self, card, installed, funds.cash - pool);
        let cash = pool + prevention;
        let cards = extra + hits;
        if cash > funds.cash || cards > funds.cards {
            return None;
        }
        if !forced
            && !self.would_trash(
                card,
                installed,
                &TrashQuote {
                    cash: funds.cash,
                    fee: cash,
                    grip: funds.cards,
                    committed: extra,
                    hits,
                    left,
                },
            )
        {
            return None;
        }
        Some(self.after_trash(Funding {
            cash: funds.cash - cash,
            temporary: funds.temporary - temporary,
            restricted_spent: funds.restricted_spent + restricted,
            cards: funds.cards - cards,
            ..funds
        }))
    }
}

/// Pay the observers that are active *at* each trash, including the
/// departing card. The first-installed trigger is spent across copies.
#[derive(Clone, Copy, Default)]
struct Trashes {
    installed: bool,
    removed: TrashHits,
    /// The observed table still includes sources trashed in this forecast.
    released_point_tax: i64,
}

impl Trashes {
    fn loss(self, seat: &Seat<'_>, card: &Seen, installed: bool, cash: i64) -> (i64, i64) {
        let mut hits = seat.trash_observers(installed && !self.installed);
        hits.points = (hits.points - self.removed.points).max(0);
        hits.net = (hits.net - self.removed.net).clamp(0, hits.points);
        if installed {
            hits.departure(card);
        }
        let (covered, price) = seat.paid_trash_prevention(hits.net, cash);
        (hits.points - covered, price)
    }

    fn remove(&mut self, card: &Seen) -> i64 {
        self.installed = true;
        if card.rezzed
            && !card.suppressed
            && let Some(id) = card.print()
        {
            self.removed.observe(id, false);
        }
        let tax: i64 = card.corp_subtree().map(Seen::runner_point_tax).sum();
        self.released_point_tax += tax;
        tax
    }
}

/// Branch-local accounting for an ordered breach. A failed forecast
/// cannot support another guaranteed action on this branch.
#[derive(Clone, Copy)]
pub(super) struct Breach {
    pub funds: Funding,
    pub clicks: i64,
    pub points: i64,
    pub claims: prize::Steals,
    pub trashable: bool,
    pub return_tax: Option<SiteTax>,
    trashes: Trashes,
    observed_agenda: Option<prize::Agenda>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Outcome {
    Leave,
    Trash,
    Steal,
}

impl Breach {
    pub(super) fn start(seat: &Seat<'_>, funds: Funding, clicks: i64) -> Self {
        Self {
            funds,
            clicks,
            points: seat.view.runner.points,
            claims: prize::Steals::default(),
            trashable: seat.view.runner.trashable_access,
            return_tax: None,
            trashes: Trashes::default(),
            observed_agenda: None,
        }
    }

    fn without(&self, site: &Server, removed: SiteTax) -> SiteTax {
        let mut tax = self.return_tax.unwrap_or_else(|| SiteTax::installed(site));
        tax.credits -= removed.credits;
        tax.clicks -= removed.clicks;
        tax.grip -= removed.grip;
        tax.net -= removed.net;
        tax.copy &= !removed.copy;
        tax
    }

    /// A lingering tax disappears when the run ends. Leave a second
    /// upgrade in play if its alternative cost is cheaper on the next trip.
    fn strands_steal(&self, seat: &Seat<'_>, site: &Server, tax: SiteTax, remaining: i64) -> bool {
        if self.clicks == 0 || remaining >= self.funds.cash || seat.level != ARCHITECT {
            return false;
        }
        let agenda = self
            .observed_agenda
            .or_else(|| seat.known_root_agenda(site));
        let Some(agenda) = agenda else {
            return false;
        };
        let can_pay = |charges, cash| {
            seat.return_steal(site, agenda, charges).is_some_and(|s| {
                s.credits <= cash + seat.view.corp.bad_pub
                    && s.cards <= self.funds.cards
                    && s.clicks < self.clicks
            })
        };
        can_pay(
            self.return_tax.unwrap_or_else(|| SiteTax::installed(site)),
            self.funds.cash,
        ) && !can_pay(self.without(site, tax), remaining)
    }

    pub(super) fn must_trash(&self, seat: &Seat<'_>, card: &Seen, installed: bool) -> bool {
        use trace7_rules::cards::{Event, effects};
        (installed
            && card
                .live_text()
                .is_some_and(|d| d.modifiers.contains(&Modifier::TrashRequired)))
            || !self.trashable
                && seat.runner_texts().any(|id| {
                    effects(id, Event::FirstTrashableAccess)
                        .any(|fx| matches!(fx, Effect::Runner(RunnerEffect::RequireTrash)))
                })
    }

    /// Entry has already depleted the relevant accounts. Apply the steal
    /// only if every remaining cost and the turn allowance are available.
    fn steal(&mut self, seat: &Seat<'_>, agenda: prize::Agenda, quote: prize::Quote) -> Outcome {
        let Some(claims) = self.claims.combine(quote.claims) else {
            return Outcome::Leave;
        };
        let due = quote.steal;
        if self.clicks < due.clicks || self.funds.cards < due.cards {
            return Outcome::Leave;
        }
        let Some(funds) = self.funds.pay(due.credits) else {
            return Outcome::Leave;
        };
        self.funds = funds;
        self.clicks -= due.clicks;
        self.funds.cards -= due.cards;
        self.points += quote.points;
        if self.points < seat.view.runner.goal {
            // The immediate response still belongs to this run. Debit
            // expiring credits first, as for the steal itself.
            let available = self.funds.temporary + self.funds.cash;
            let mut remaining = available;
            self.funds.cards -= seat.theft_hit(
                agenda.id,
                self.claims.count == 0,
                &mut self.clicks,
                &mut remaining,
            );
            self.funds.cash = self.funds.cash.min(remaining);
            self.funds.temporary = remaining - self.funds.cash;
        }
        self.claims = claims;
        Outcome::Steal
    }

    pub(super) fn visit(
        &mut self,
        seat: &Seat<'_>,
        site: &Server,
        card: &Seen,
        installed: bool,
    ) -> Option<Outcome> {
        self.access(seat, site, card, installed, true, 0)
    }

    /// An incidental card does not have to leave R&D to reach another
    /// card in the same breach. Preserve the money for known steals.
    pub(super) fn inspect_rd(&mut self, seat: &Seat<'_>, card: &Seen) -> Option<Outcome> {
        self.access(seat, seat.server("rd"), card, false, false, 0)
    }

    pub(super) fn access(
        &mut self,
        seat: &Seat<'_>,
        site: &Server,
        card: &Seen,
        installed: bool,
        optional_trash: bool,
        reserve: i64,
    ) -> Option<Outcome> {
        use trace7_rules::cards::{Event, effects};
        let id = card.print()?;
        let place = if installed {
            AccessSite::Installed
        } else {
            AccessSite::pile(&site.id)
        };
        let archives = place == AccessSite::Archives;
        let mut after = *self;
        let mut outcome = Outcome::Leave;
        if id.card().kind == Kind::Agenda {
            let agenda = if installed {
                prize::Agenda::installed(id, card)
            } else {
                prize::Agenda::pile(id, site)
            };
            let quote = seat.quote_agenda_after(
                site,
                agenda,
                seat.local_steal_tax(site),
                false,
                self.points,
                self.trashes.released_point_tax,
            );
            // Even when the theft is forbidden, access has its own cost.
            let entry = quote.map_or_else(|| agenda.entry(seat, site), |q| q.entry);
            let Some(funds) = after.funds.pay(entry.credits) else {
                return Some(Outcome::Leave);
            };
            after.funds = funds;
            after.funds.cards -= entry.cards;
            if let Some(q) = quote {
                let mut paid = after;
                // Choosing to leave a paid steal to cover a later hit
                // cannot refund an access fee or avoid its entry damage.
                if paid.steal(seat, agenda, q) == Outcome::Steal
                    && (q.steal == planning::Spend::default()
                        || paid.points >= seat.view.runner.goal
                        || paid.funds.cards >= reserve)
                {
                    after = paid;
                    outcome = Outcome::Steal;
                }
            }
            if outcome == Outcome::Leave && installed {
                after.observed_agenda = Some(agenda);
            }
        } else {
            if installed {
                let Some(funds) = seat.enter_root(site, after.funds) else {
                    return Some(Outcome::Leave);
                };
                after.funds = funds;
            }
            if !card.suppressed {
                after.funds.cards -=
                    seat.single_access_damage(id, place, card.counters.advancement);
            }
            if id.card().trash.is_some() {
                let forced = self.must_trash(seat, card, installed);
                after.trashable = true;
                if !archives
                    && (forced || optional_trash)
                    && let Some(next) = seat.purchase_on(
                        card,
                        installed,
                        forced,
                        after.funds,
                        after.trashes,
                        after.clicks,
                    )
                {
                    if installed && card.rezzed && !card.suppressed {
                        let tax = SiteTax::from_print(id);
                        if tax != SiteTax::default() {
                            if !forced && self.strands_steal(seat, site, tax, next.cash) {
                                *self = after;
                                return Some(Outcome::Leave);
                            }
                            after.return_tax = Some(self.without(site, tax));
                        }
                    }
                    after.funds = next;
                    if installed {
                        // Existing agendas recover immediately. Later steals
                        // enter under the remaining sources in this forecast.
                        let released = after.trashes.remove(card);
                        after.points +=
                            released * (seat.view.runner.scored.len() as i64 + after.claims.count);
                    }
                    outcome = Outcome::Trash;
                    if !card.suppressed
                        && let Some(d) = rules(card)
                    {
                        for hint in d.ai {
                            if let Hint::TrashPoints(n) = hint {
                                after.points += i64::from(*n);
                            }
                        }
                    }
                }
            }
        }
        if after.funds.cards < 0
            || after.funds.cards < self.funds.cards
                && seat
                    .hand
                    .iter()
                    .filter_map(Visible::print)
                    .any(|p| effects(p, Event::NetOrMeatDamageTrash).next().is_some())
        {
            return None;
        }
        *self = after;
        Some(outcome)
    }
}

impl Seat<'_> {
    /// Both bidders see the Runner's remaining clicks and grip. The trace
    /// precedes access, so winning it must still leave the entire entry and
    /// steal payment. Only a disclosed win can exceed the usual bid ceiling.
    pub(crate) fn trace_steal_fee(
        &self,
        site: &Server,
        slot: &Seen,
        id: PrintId,
        must_win: bool,
    ) -> Option<i64> {
        let agenda = prize::Agenda::installed(id, slot);
        let quote = self.quote_agenda(site, agenda, SiteTax::active(site), false)?;
        let runner = &self.view.runner;
        let cost = quote.total();
        ((!must_win || near_win(runner, quote.points))
            && cost.clicks <= runner.clicks
            && cost.cards <= runner.hand_size as i64)
            .then_some(cost.credits)
    }

    pub(super) fn known_root_agenda(&self, site: &Server) -> Option<prize::Agenda> {
        site.root_contents().find_map(|p| {
            let id = p
                .print()
                .or_else(|| self.memory.knowledge.known_root(&p.uid))?;
            (id.card().kind == Kind::Agenda).then_some(prize::Agenda::installed(id, p))
        })
    }

    /// A tax already charged to the current run still applies to later
    /// accesses. When a remote's single prize is known, reserve its real
    /// steal price only if the other requirements can also be met.
    pub(crate) fn remaining_steal_fee(&self, card: &Seen) -> i64 {
        let v = self.view;
        let Some(left) = v.access_total.and_then(|n| n.checked_sub(v.access_index)) else {
            return 0;
        };
        if self.level != ARCHITECT
            || left == 0
            || rules(card).is_some_and(|d| d.global_steal_fee().base != 0)
        {
            return 0;
        }
        let Some(name) = v.access_server.as_deref() else {
            return 0;
        };
        if !self.steal_window().may_steal(name == "archives") {
            return 0;
        }
        let site = self.server(name);
        if let Some(agenda) = self.known_root_agenda(site) {
            return self
                .quote_agenda(site, agenda, SiteTax::active(site), false)
                .map(prize::Quote::total)
                .filter(|s| s.clicks <= self.clicks && s.cards <= self.hand.len() as i64)
                .map_or(0, |s| s.credits);
        }
        let tax = self.steal_taxes(site);
        let mut reserve = 0;
        if name == "rd" {
            let mut points = v.runner.points;
            let mut claims = prize::Steals::default();
            for &print in self.memory.knowledge.upcoming_rd(left).iter().flatten() {
                let agenda = prize::Agenda::pile(print, site);
                if let Some(price) = self.quote_agenda(site, agenda, SiteTax::active(site), false) {
                    let Some(next) = claims.combine(price.claims) else {
                        break;
                    };
                    claims = next;
                    reserve += price.steal.credits;
                    points += price.points;
                    if points >= v.runner.goal {
                        break;
                    }
                }
            }
        }
        tax.pool.max(reserve)
    }

    pub(crate) fn preserve_steal(&self, source: &Seen, fee: i64) -> bool {
        let Some(print) = source.print() else {
            return false;
        };
        let tax = SiteTax::from_print(print);
        if tax == SiteTax::default() || source.suppressed || !source.rezzed || fee <= 0 {
            return false;
        }
        let Some(site) = self
            .view
            .servers
            .iter()
            .find(|s| s.root_contents().any(|p| p.uid == source.uid))
        else {
            return false;
        };
        Breach::start(
            self,
            Funding {
                cash: self.credits,
                cards: self.hand.len() as i64,
                ..Default::default()
            },
            self.clicks,
        )
        .strands_steal(self, site, tax, self.credits - fee)
    }

    /// Defer persistent taxes until after accesses that could score.
    /// Among the taxes prioritise net savings, preserving the public
    /// installation order for ties even when the offer list is reordered.
    pub(crate) fn breach_order(&self, offer: &Offer) -> Option<i64> {
        let key = offer.card.as_ref()?;
        let site = self
            .view
            .servers
            .iter()
            .find(|s| s.root_contents().any(|p| &p.uid == key))?;
        let deferred = |p: &Seen| {
            let id = p.print()?;
            let tax = SiteTax::from_print(id);
            (tax != SiteTax::default() || access_trace::restriction(p).is_some())
                .then_some(self.trash_price(p, id, true)? - tax.credits)
        };
        let target = site.root_contents().find(|p| &p.uid == key)?;
        let savings = deferred(target)?;
        let mut rank = 0;
        let mut earlier = true;
        for other in site.root_contents() {
            if &other.uid == key {
                earlier = false;
                continue;
            }
            if deferred(other).is_some_and(|net| net < savings || (net == savings && earlier)) {
                rank += 1;
            }
        }
        Some(-rank)
    }
}

impl Seat<'_> {
    /// When every possible reveal either wins or leaves the Runner's
    /// resources unchanged, a large Archives can be checked without
    /// enumerating permutations or assuming a particular hidden order.
    pub(crate) fn free_archives_access(&self, site: &Server) -> bool {
        use trace7_rules::cards::Event;
        let v = self.view;
        if site.id != "archives"
            || !site.root_slots().is_empty()
            || v.corp.discard.is_empty()
            || v.run
                .as_ref()
                .is_some_and(|r| r.source.is_some() || r.no_access || r.no_steal || r.no_spend)
            || v.runner.goal - v.runner.points != 1
        {
            return false;
        }
        let listens = |id: PrintId| {
            definition(id).is_some_and(|d| {
                d.triggers
                    .iter()
                    .any(|t| matches!(t.on, Event::JackedOut | Event::SuccessfulRun))
            })
        };
        if self
            .runner_texts()
            .chain(v.corp.active_identity)
            .chain(
                v.servers
                    .iter()
                    .flat_map(|s| s.root_contents().chain(&s.ice))
                    .filter(|p| p.rezzed && !p.suppressed)
                    .filter_map(Visible::print),
            )
            .any(listens)
        {
            return false;
        }
        let resources = Funding {
            cash: self.credits,
            temporary: v.run.as_ref().map_or(v.corp.bad_pub, |r| r.credits),
            cards: self.hand.len() as i64,
            ..Default::default()
        };
        let safe = |id: PrintId| {
            if definition(id).is_some_and(|d| d.triggers.iter().any(|t| t.on == Event::Accessed)) {
                return false;
            }
            if id.card().kind != Kind::Agenda {
                return true;
            }
            let mut b = Breach::start(self, resources, self.clicks);
            let card = Seen {
                id: Some(id),
                ..Default::default()
            };
            match b.visit(self, site, &card, false) {
                Some(Outcome::Leave) => b.funds.cards == resources.cards,
                Some(Outcome::Steal) => b.points >= v.runner.goal,
                _ => false,
            }
        };
        if !v.corp.discard.iter().filter_map(Visible::print).all(safe) {
            return false;
        }
        if v.corp.discard.iter().all(|p| p.print().is_some()) {
            return true;
        }
        let Some(list) = self.opponent else {
            return false;
        };
        let mut possible = list
            .keys()
            .copied()
            .filter(|id| self.memory.knowledge.copies(Some(list), *id) > 0)
            .peekable();
        possible.peek().is_some() && possible.all(safe)
    }
}

impl Seat<'_> {
    pub(crate) fn damage_on_own_trash(&self, card: &Seen) -> i64 {
        let mut hits = TrashHits::default();
        hits.departure(card);
        hits.points
    }

    /// Damage left for the grip and prevention paid from the post-fee pool.
    pub(crate) fn trash_loss(&self, card: &Seen, installed: bool, cash: i64) -> (i64, i64) {
        Trashes::default().loss(self, card, installed, cash)
    }

    pub(crate) fn winning_access_trigger(&self, card: &Seen) -> bool {
        card.rezzed
            && !card.suppressed
            && rules(card)
                .and_then(|d| d.points_on_agenda_access())
                .is_some_and(|n| near_win(&self.view.corp, i64::from(n)))
    }

    fn scoring_lock(&self, site: &Server) -> bool {
        site.root_contents()
            .any(|p| p.counters.advancement > 0 || agenda(p))
            && site
                .root_contents()
                .any(|p| p.rezzed && !p.suppressed && crate::tolls::locks_until_hq(p))
    }

    /// The first breach can remove the protection. Only a subsequent
    /// successful HQ run unlocks the remote.
    pub(crate) fn protects_scoring_lock(&self, card: &Seen) -> bool {
        card.rezzed
            && !card.suppressed
            && crate::tolls::suppresses_success(card)
            && self.server("hq").root_contents().any(|p| p.uid == card.uid)
            && self.view.servers.iter().any(|s| self.scoring_lock(s))
    }

    /// Price an immediate lock or loss before valuing the breach itself.
    pub(super) fn root_priority(&self, target: &Server, bank: i64, grip: i64) -> i64 {
        let mut priority = 0;
        for site in &self.view.servers {
            for root in site.root_contents().filter(|p| p.rezzed && !p.suppressed) {
                let Some(d) = rules(root) else { continue };
                if site.id == target.id && self.lethal_defense_trace(d, bank, grip) {
                    return -1;
                }
                if d.modifiers.contains(&Modifier::NoRunHere) {
                    if site.id == target.id {
                        return -1;
                    }
                    if target.id == "hq" && !self.success_blocked("hq") && self.scoring_lock(site) {
                        priority += 800;
                    }
                }
                if site.id != target.id
                    && self.winning_access_trigger(root)
                    && (target.id == "rd"
                        || target.id == "hq" && self.view.corp.hand_size > 0
                        || target.root_contents().any(agenda))
                {
                    return -1;
                }
            }
        }
        priority
    }
}
