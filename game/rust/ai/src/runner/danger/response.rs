//! A successful run may authorize several separate responses. At each
//! payment the Runner either pays in full or absorbs the entire hit.
use super::*;
use crate::tactics::response::recovery;

impl Seat<'_> {
    /// A visible agenda is already outside the unknown pool. Settle its
    /// own steal costs before checking what the Corp can play next turn.
    pub(in crate::runner) fn exposed_steal_risk(
        &self,
        site: &Server,
        path: &Approach,
        cash: i64,
        income: i64,
        setup_draws: i64,
    ) -> Option<bool> {
        use crate::runner::access::{Breach, Funding, Outcome};
        let target = site.root.iter().find(|p| agenda(*p))?;
        let permanent = (cash - path.drained).min(path.credits).max(0);
        let drawn = self.access_cover(&site.id, setup_draws);
        let funds = Funding {
            cash: permanent + income,
            temporary: path.credits - permanent,
            cards: path.grip + drawn,
            ..Default::default()
        };
        let mut breach = Breach::start(self, funds, path.clicks);
        if breach.visit(self, site, target, true)? != Outcome::Steal {
            return None;
        }
        let level = breach.points.max(self.view.corp.points);
        let left = breach.funds;
        Some(
            breach.points < self.view.runner.goal
                && (!self.success_blocked(&site.id) || self.exposed_to_response())
                && self.success_damage(left.cards, left.cash, level, false)
                && self.score_window(site).wins < 0.5
                && !self.can_recover(
                    left.cards,
                    left.cash,
                    breach.clicks,
                    self.view.runner.deck - setup_draws - drawn,
                    level,
                    false,
                ),
        )
    }

    /// Use the same survival decision after passing the last ice and
    /// immediately before agreeing to take damage to pass it.
    pub(crate) fn escape_success(&self, site: &Server, grip: i64) -> bool {
        if self.level != ARCHITECT || self.opponent.is_none() {
            return false;
        }
        let Some(run) = &self.view.run else {
            return false;
        };
        let v = self.view;
        let Some(budget) = self.success_budget(grip) else {
            return false;
        };
        if !run.no_access
            && self.ambush_reply(
                site,
                grip + self.access_cover(&site.id, 0),
                self.clicks,
                budget.corp,
            )
        {
            return true;
        }
        if self.projected_success().is_none() && !self.exposed_to_response() {
            return false;
        }
        self.withdraw_for_reply(
            site,
            budget.funds.cards,
            budget.bank,
            self.clicks,
            v.runner.deck - budget.drawn,
            || !run.no_access && !run.no_steal && self.win_on_this_breach(site, budget.funds),
        )
    }

    /// A success opens the same reply whether forecast at launch or
    /// observed after passage. Temporary credits expire before defense.
    pub(in crate::runner) fn withdraw_for_reply(
        &self,
        site: &Server,
        cards: i64,
        cash: i64,
        clicks: i64,
        deck: i64,
        win: impl FnOnce() -> bool,
    ) -> bool {
        let v = self.view;
        let current = v.corp.points.max(v.runner.points);
        let remote = !matches!(site.id.as_str(), "archives" | "rd" | "hq")
            && site
                .root
                .iter()
                .any(|p| p.print().is_none_or(|id| id.card().kind == Kind::Agenda));
        let threat = if remote {
            site.root
                .iter()
                .find(|p| agenda(*p))
                .and_then(|p| crate::prizes::prize(p.print()?, false))
                .map_or_else(
                    || self.steal_threat(),
                    |n| current.max(v.runner.points + n as i64),
                )
        } else {
            current
        };
        if remote && near_win(&v.corp, 3) {
            return false;
        }
        if !self.success_damage(cards, cash, threat, false)
            || self.can_recover(cards, cash, clicks, deck, threat, false)
        {
            return false;
        }
        // Once exposed, another approach can spend the last defense.
        // Withdraw only when stopping can still save us. At movement
        // the money and click spent reaching this point are already gone.
        if self.exposed_to_response()
            && threat == current
            && !self.can_recover(
                self.hand.len() as i64,
                self.credits,
                self.clicks,
                v.runner.deck,
                current,
                false,
            )
        {
            return false;
        }
        !win()
    }

    pub(in crate::runner) fn exposed_to_response(&self) -> bool {
        self.level == ARCHITECT
            && (self.memory.runs.successful() || !self.view.central_runs.is_empty())
    }

    /// Divide the remaining actions between grip and credit defenses.
    /// The same click cannot both draw a card and protect it with a payment.
    pub(in crate::runner) fn can_recover(
        &self,
        grip: i64,
        cash: i64,
        left: i64,
        deck: i64,
        threat: i64,
        spare: bool,
    ) -> bool {
        let basic = |grip: i64, cash: i64, left: i64, deck: i64| {
            let limit = self.view.runner.limit;
            let prior_draws = (self.view.runner.deck - deck).max(0);
            let available = self
                .view
                .runner
                .draw_limit
                .map_or(deck, |n| deck.min((n as i64 - prior_draws).max(0)));
            let draws = left.min(available).min(limit - grip).max(0);
            (0..=draws).any(|draw| {
                let hand = limit.min(grip + draw);
                let money = cash + left - draw;
                !self.response_risk(hand, money, threat)
                    && (!spare || !self.success_damage(hand, money, threat, true))
            })
        };
        if basic(grip, cash, left, deck) {
            return true;
        }

        // One guaranteed event may cross a payment threshold that all
        // remaining basic clicks miss. Never count a card spent on the
        // route, randomly lost to damage, or yet to be drawn.
        let drawn = (self.view.runner.deck - deck).max(0);
        if left <= 0 || grip - drawn < self.hand.len() as i64 {
            return false;
        }
        self.hand
            .iter()
            .filter_map(|p| {
                let id = p.print()?;
                let offer =
                    self.view.offers.iter().find(|a| {
                        a.kind == "play" && a.card.as_ref() == Some(&p.uid) && !a.secondary
                    });
                let terms = match offer {
                    Some(a) => crate::runner::economy::Income::from_offer(self, a)?,
                    None => crate::runner::economy::Income::from_print(id, None)?,
                };
                Some(terms)
            })
            .any(|e| {
                let bank = (e.cost - cash).max(0);
                let clicks = left - bank - e.clicks;
                if clicks < 0 {
                    return false;
                }
                let draw = e.draw.min(deck).min(
                    self.view
                        .runner
                        .draw_limit
                        .map_or(deck, |n| (n as i64 - drawn).max(0)),
                );
                basic(
                    grip - 1 + draw,
                    cash + bank - e.cost + e.credits,
                    clicks,
                    deck - draw,
                )
            })
    }

    pub(in crate::runner) fn defense_click(&self, draw: bool) -> Option<i64> {
        let r = &self.view.runner;
        if self.opponent.is_none() || self.clicks <= 0 || (draw && r.deck == 0) {
            return None;
        }
        let grip = self.hand.len() as i64;
        let threat = self.view.corp.points.max(r.points);
        let left = self.clicks - 1;
        let recover = |spare, act: bool| {
            let cards = i64::from(act && draw);
            self.can_recover(
                grip + cards,
                r.credits + i64::from(act && !draw),
                left,
                r.deck - cards,
                threat,
                spare,
            )
        };
        if !recover(false, false) && recover(false, true) {
            return Some(if draw { 120 } else { 110 });
        }
        if left == 0
            && self.success_damage(grip.min(r.limit), r.credits, threat, true)
            && !recover(true, false)
            && recover(true, true)
        {
            return Some(70);
        }
        None
    }

    pub(crate) fn risks_last_defense(&self, a: &Offer, d: &Definition) -> bool {
        let r = &self.view.runner;
        let left = self.clicks - a.click_cost.max(1);
        let grip = self.hand.len() as i64;
        let threat = self.view.corp.points.max(r.points);
        let ran = self.memory.runs.attempts() > 0 || r.successful_run;
        if self.level == ARCHITECT
            && left >= 0
            && self.net_exposed(self.grip_after_draws(grip - 1, left), ran)
            && !self.net_exposed(self.grip_after_draws(grip, self.clicks), ran)
            && d.play_economy().draw == 0
            && self.conditional_refill(d, a).is_none_or(|e| e.draw == 0)
            && d.clear_or_draw().is_none()
            && !d.play.iter().any(|e| matches!(e, Effect::GainClicks(_)))
        {
            return true;
        }
        if self.opponent.is_none() || !self.exposed_to_response() || left < 0 {
            return false;
        }
        let (income, draws, lose) = d
            .ai
            .iter()
            .find_map(|h| match h {
                Hint::Refill => {
                    let terms = d.play_economy();
                    Some((terms.credits, terms.draw, i64::from(terms.lose_click)))
                }
                Hint::DrawBy(trace7_rules::cards::behavior::Count::RunnerClicks) => {
                    Some((0, left, 0))
                }
                _ => None,
            })
            .or_else(|| {
                crate::runner::economy::Income::from_offer(self, a).map(|e| (e.credits, e.draw, 0))
            })
            .or_else(|| {
                self.conditional_refill(d, a)
                    .map(|e| (e.credits, e.draw, 0))
            })
            .unwrap_or_default();
        let draw = draws.min(r.deck);
        self.can_recover(grip, r.credits, self.clicks, r.deck, threat, false)
            && !self.can_recover(
                grip - 1 + draw,
                r.credits - cost(a) + income,
                (left - lose).max(0),
                r.deck - draw,
                threat,
                false,
            )
    }

    pub(crate) fn tag_escape(&self, a: &Offer) -> Option<i64> {
        if self.corp() {
            return None;
        }
        let answer = a.answer?;
        let d = rules(self.view.focus.as_ref()?)?;
        let terms = d.play_tag_offer()?;
        let fee = i64::from(terms.credits);
        let r = &self.view.runner;
        let c = &self.view.corp;
        let income_at_risk = self.rig().any(|p| {
            p.id.is_some_and(|id| id.card().kind == Kind::Resource)
                && rules(p).is_some_and(Definition::collects_counters)
        });
        let exposed = self.view.active.is_corp()
            && r.tags == 0
            && c.clicks > 0
            && c.hand_size > 0
            && self.lethal_tag_follow_up(
                self.hand.len() as i64,
                c.credits + c.clicks - 1,
                r.tags + i64::from(terms.tags),
            );
        let pay = exposed || r.clicks == 0 && (r.credits >= fee + 2 || income_at_risk);
        Some(if answer != pay { 155 } else { 0 })
    }

    /// Project the threat level after a possible steal. A winning agenda
    /// ends the game before the Corp gets another turn.
    pub(in crate::runner) fn steal_threat(&self) -> i64 {
        let v = self.view;
        let now = v.corp.points.max(v.runner.points);
        self.opponent
            .into_iter()
            .flat_map(List::keys)
            .filter(|id| {
                id.card().kind == Kind::Agenda
                    && self.memory.knowledge.copies(self.opponent, **id) > 0
            })
            .filter_map(|id| crate::prizes::prize(*id, false))
            .map(|n| v.runner.points + n as i64)
            .filter(|&n| n < v.runner.goal)
            .fold(now, i64::max)
    }

    pub(crate) fn response_risk(&self, grip: i64, credits: i64, threat: i64) -> bool {
        let c = &self.view.corp;
        if self.level != ARCHITECT || c.deck == 0 || self.flatline_blocked() {
            return false;
        }
        self.tag_response(grip, credits, threat)
            || self.success_damage(grip, credits, threat, false)
    }

    fn tag_response(&self, grip: i64, credits: i64, threat: i64) -> bool {
        let c = &self.view.corp;
        // The current hand and the next draw supply both halves. Only
        // one click remains for the Corp to bank before playing them.
        if let Some(list) = self.opponent
            && c.hand_size > 0
            && c.deck > 0
        {
            for tag in list
                .keys()
                .copied()
                .filter(|tag| tag.card().kind == Kind::Operation)
            {
                let Some(d) = definition(tag) else {
                    continue;
                };
                let known = &self.memory.knowledge;
                let (extra, bid) = if let Some(terms) = d.play_tag_offer() {
                    if credits >= i64::from(terms.credits) {
                        continue;
                    }
                    (i64::from(terms.tags), 0)
                } else if let Some(t) = d.trace.filter(|t| t.single_tag()) {
                    // Don't veto runs merely because a registered combo
                    // exists. Require current HQ or draw evidence of a
                    // tag plan, then pay the same winning bid as the Corp.
                    if !known.known_hq().chain(known.top()).any(|id| {
                        id == tag
                            || definition(id)
                                .is_some_and(|d| d.requires_tags() || d.tag_scaled_damage())
                    }) {
                        continue;
                    }
                    (
                        1,
                        (1 + credits - self.trace_floor(i64::from(t.base))).max(0),
                    )
                } else {
                    continue;
                };
                if !trace7_rules::play::PlayForecast::success_response(d, threat)
                    || self.incoming_copies(tag) == 0
                {
                    continue;
                }
                if tag.card().has_subtype("terminal") {
                    continue;
                }
                let left = 3 - i64::from(trace7_rules::printed_play_clicks(tag));
                let cash = c.credits + self.start_income()
                    - i64::from(tag.card().cost.unwrap_or_default())
                    - bid;
                let tags = self.view.runner.tags + extra;
                if self.payable_tag_kill(grip, tags, |attack, fee| {
                    let bank = left - i64::from(trace7_rules::printed_play_clicks(attack));
                    if bank < 0 || fee > cash + bank || self.incoming_copies(attack) == 0 {
                        return false;
                    }
                    // One unknown slot cannot supply both operations.
                    let others = known
                        .known_hq()
                        .chain(known.top())
                        .filter(|&id| id != tag && id != attack)
                        .count();
                    others < c.hand_size && attack != tag
                }) {
                    return true;
                }
            }
        }
        false
    }

    pub(crate) fn lethal_tag_follow_up(&self, grip: i64, cash: i64, tags: i64) -> bool {
        self.payable_tag_kill(grip, tags, |_, fee| fee <= cash)
    }

    /// A survivable encounter can still turn on a lethal next-turn
    /// operation. Check the public conditions and basic recovery time.
    /// This is a possible reply, with no inference about hidden HQ.
    pub(in crate::runner) fn exposed_tag_hit(
        &self,
        grip: i64,
        clicks: i64,
        credits: i64,
        extra: i64,
    ) -> bool {
        let r = &self.view.runner;
        let tags = r.tags + extra;
        if !r.tagged_with(tags)
            || self.view.corp.deck == 0
            || (!r.tagged_with(0) && self.clicks_to_clear_tags(tags, credits.max(0)) <= clicks)
        {
            return false;
        }
        self.next_tag_kill(grip, tags, self.view.corp.credits)
    }

    /// Only money left after resolving the threat can buy the reply.
    /// Budget the actual operation clicks, public automatic income
    /// and a known transaction. For the Runner a title located deeper
    /// in R&D cannot also be in HQ after the mandatory draw.
    fn next_tag_kill(&self, grip: i64, tags: i64, cash: i64) -> bool {
        self.payable_tag_kill(grip, tags, |id, fee| {
            let spare = 3 - i64::from(trace7_rules::printed_play_clicks(id));
            spare >= 0
                && (self.corp() || self.incoming_copies(id) > 0)
                && fee <= self.corp_reply_at(cash, 3, 1).bank(spare)
        })
    }

    /// Delay a nonwinning, last-click check of an unknown remote when
    /// one paid trap and one plausible, funded operation can flatline.
    /// Earlier clicks leave a chance to clear the tag or rebuild grip.
    pub(super) fn trap_tag_reply(&self, site: &Server, grip: i64, bank: i64) -> bool {
        let [root] = site.root.as_slice() else {
            return false;
        };
        let Some(list) = self.opponent else {
            return false;
        };
        let known = &self.memory.knowledge;
        let v = self.view;
        let r = &v.runner;
        if root.counters.advancement > 0
            || root.suppressed
            || root.print().is_some()
            || known.known_root(&root.uid).is_some()
            || v.corp.deck == 0
            || r.tagged()
        {
            return false;
        }
        let possible = |id| known.unlocated(list, id).unwrap_or_default() > 0;
        // No location is inferred. Preserve the chance to finish now
        // and any public response that could avoid the tag entirely.
        if list.keys().any(|&id| {
            crate::prizes::prize(id, false).is_some_and(|n| near_win(r, n as i64)) && possible(id)
        }) || r
            .active_identity
            .into_iter()
            .chain(self.rig().filter(|p| !p.suppressed).filter_map(|p| p.id))
            .filter_map(definition)
            .any(|d| {
                d.triggers
                    .iter()
                    .any(|t| t.on == trace7_rules::cards::Event::BeforeTag)
                    || d.modifiers.contains(&Modifier::PreventFirstTagEachRun)
                    || d.modifiers.contains(&Modifier::PreventTagsOnOwnRun)
            })
        {
            return false;
        }
        list.keys().any(|&id| {
            if id.card().kind != Kind::Asset {
                return false;
            }
            let Some(d) = definition(id) else {
                return false;
            };
            let Some(tags) = d.access_tags() else {
                return false;
            };
            let Some(hit) = d.ambush(AccessSite::Installed) else {
                return false;
            };
            if tags.tags == 0 || tags.credits != hit.cost || !possible(id) {
                return false;
            }
            let Some(raw) = hit.affordable_damage(bank, 0) else {
                return false;
            };
            let left = grip - (raw - self.access_shield(hit.kind(), raw)).max(0);
            // Immediate losses already have an access decision.
            left >= 0
                && self.next_tag_kill(
                    left.min(r.limit),
                    i64::from(tags.tags),
                    bank - i64::from(hit.cost),
                )
        })
    }

    fn payable_tag_kill(
        &self,
        grip: i64,
        tags: i64,
        payable: impl Fn(PrintId, i64) -> bool,
    ) -> bool {
        let list = if self.corp() { self.own } else { self.opponent };
        if self.flatline_blocked() || list.is_none() {
            return false;
        }
        self.memory.knowledge.tag_finishers(list).any(|id| {
            if id.card().kind != Kind::Operation {
                return false;
            }
            let Some(d) = definition(id) else {
                return false;
            };
            self.tag_attack(id, d, tags) > grip
                && payable(id, i64::from(id.card().cost.unwrap_or_default()))
        })
    }

    /// Copies that could be in HQ after the mandatory draw. A card
    /// known deeper in R&D cannot also occupy an unknown hand slot.
    pub(in crate::runner) fn incoming_copies(&self, id: PrintId) -> i64 {
        let known = &self.memory.knowledge;
        let other = known
            .known_hq()
            .chain(known.top())
            .filter(|&p| p != id)
            .count();
        let deeper = known
            .depths()
            .iter()
            .skip(1)
            .filter(|&&p| p == Some(id))
            .count();
        let available = usize::from(known.copies(self.opponent, id)).saturating_sub(deeper);
        available.min((self.view.corp.hand_size + 1).saturating_sub(other)) as i64
    }

    /// A possible second hit can justify saving up before a steal.
    /// Keep the stronger evidence requirement when deciding to abandon
    /// a breach. Stop drawing if even a full grip needs a paid defense.
    pub(in crate::runner) fn response_reserve(&self, draw: bool) -> Option<i64> {
        let list = self.opponent?;
        let r = &self.view.runner;
        let grip = (self.hand.len() as i64).min(r.limit);
        let room = (grip + r.deck).min(r.limit);
        // Before the first run, a draw can cover damage after an unpaid
        // tag as well. Stop when the tag can be avoided or the hit still
        // kills at the grip limit.
        let level = r.points.max(self.view.corp.points);
        if draw
            && room > grip
            && self.level == ARCHITECT
            && self.tag_response(grip, self.credits, level)
            && !self.tag_response(room, self.credits, level)
        {
            return Some(85);
        }
        if !preventable_damage().iter().any(|p| list.contains_key(p)) {
            return None;
        }
        let threat = self.steal_threat();
        // Planning ahead for two *unseen* operations is different
        // from buying the last defense after a successful run. Price
        // that speculative pair against spending another click now.
        // Treat one click as 1/40 of a game (ten Runner turns). This
        // conservative pool excludes Archives and any concealed slots.
        let c = &self.view.corp;
        let known = &self.memory.knowledge;
        let slots = (c.hand_size + c.deck.max(0) as usize)
            .saturating_sub(known.known_hq().count() + known.rd_sample(usize::MAX).count());
        let registration: usize = list.values().map(|&n| usize::from(n)).sum();
        let forecast =
            (!self.exposed_to_response() && registration >= slots).then_some((slots, 1. / 40.));
        if !self.success_reply(grip, self.credits, threat, true, forecast) {
            return None;
        }
        // Compare the larger grip against the same set of plausible
        // replies. Otherwise even a pair too rare to reserve against
        // can force us to take cash instead of covering one hit.
        let refill = room > grip && !self.success_reply(room, self.credits, threat, true, forecast);
        (draw == refill).then_some(85)
    }

    pub(in crate::runner) fn success_damage(
        &self,
        grip: i64,
        cash: i64,
        threat: i64,
        spare: bool,
    ) -> bool {
        self.success_reply(grip, cash, threat, spare, None)
    }

    pub(in crate::runner) fn success_reply(
        &self,
        grip: i64,
        cash: i64,
        threat: i64,
        spare: bool,
        beat: Option<(usize, f64)>,
    ) -> bool {
        let c = &self.view.corp;
        if self.level != ARCHITECT || c.deck <= 0 || self.flatline_blocked() {
            return false;
        }
        let known = &self.memory.knowledge;
        preventable_damage().iter().any(|&id| {
            let Some(d) = definition(id) else {
                return false;
            };
            let Some(terms) = d.timing.preventable_damage else {
                return false;
            };
            if self.opponent.is_some_and(|list| !list.contains_key(&id))
                || terms.amount == 0
                || terms.credits <= 0
                || !trace7_rules::play::PlayForecast::success_response(d, threat)
            {
                return false;
            }
            let covered = self.response_coverage(terms, cash, grip);
            if covered >= 3 {
                return false;
            }
            let Some(list) = self.opponent else {
                return covered == 0 && known.threat(None, id.name(), false);
            };
            let pair = known
                .known_hq()
                .chain(known.top())
                .filter(|&p| p == id)
                .take(2)
                .count()
                == 2;
            let live = self
                .incoming_copies(id)
                .min(if spare || pair { 2 } else { 1 });
            let recover = c
                .scored
                .iter()
                .filter(|p| {
                    !p.suppressed && p.counters.agenda > 0 && rules(*p).is_some_and(recovery)
                })
                .count() as i64;
            let available = live
                + if live > 0 || c.discard.iter().any(|p| p.id == Some(id)) {
                    recover.min(c.deck - 1)
                } else {
                    0
                };
            if available <= covered {
                return false;
            }
            // The ordinary escape test needs only a credible line. For
            // a second speculative winning breach, compare probabilities.
            // Reserve planning also considers an unobserved pair.
            // A known copy or recovery needs at most one unseen hit
            // and keeps the original conservative reserve.
            if let Some((slots, win)) = beat {
                use crate::prizes::combinations;
                let held = known.known_hq().chain(known.top());
                let fixed = known
                    .known_hq()
                    .chain(known.top())
                    .filter(|&p| p == id)
                    .count() as i64;
                let recovered = available - live;
                let archived = c.discard.iter().any(|p| p.id == Some(id));
                let need = (covered + 1 - recovered).max(i64::from(!archived)) - fixed;
                if need > 1 && !spare || win >= 1. {
                    return false;
                }
                if need > 0 && (!spare || need >= 2) {
                    let draws = (c.hand_size + 1).saturating_sub(held.count()).min(slots);
                    let copies = known.unlocated(list, id).unwrap_or_default().min(slots);
                    let miss = (0..(need as usize).min(draws + 1))
                        .map(|n| combinations(copies, n) * combinations(slots - copies, draws - n))
                        .sum::<f64>()
                        / combinations(slots, draws);
                    if 1. - miss <= win {
                        return false;
                    }
                }
            }
            let bank = c.credits + self.start_income();
            let price = i64::from(id.card().cost.unwrap_or_default());
            if bank + 2 - covered >= (covered + 1) * price {
                return true;
            }
            // Replace one basic credit, never a click required by a hit.
            if covered < 2
                && bank + 1 - covered + self.response_income(None) >= (covered + 1) * price
            {
                return true;
            }
            // A single transaction can fund both operations. A recovery
            // spent on the transaction cannot also recover the second hit.
            (beat.is_none() || spare)
                && covered == 1
                && list.keys().copied().any(|source| {
                    if source.card().kind != Kind::Operation {
                        return false;
                    }
                    let Some(transaction) = definition(source) else {
                        return false;
                    };
                    let [Effect::Gain(n)] = transaction.play else {
                        return false;
                    };
                    let cost = i64::from(source.card().cost.unwrap_or_default());
                    bank >= cost
                        && bank + i64::from(*n) - cost >= 2 * price
                        && (c.hand_size as i64 >= live && known.copies(Some(list), source) > 0
                            || c.deck > 1
                                && recover > 0
                                && available - 1 > covered
                                && c.discard.iter().any(|p| p.id == Some(source)))
                })
        })
    }
}
