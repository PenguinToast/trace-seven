//! Value a private R&D selection from the cards the Corp is entitled to
//! look at. Reordering uses the same forecast, with each previously
//! chosen card counting as the next draw.
use super::*;
use trace7_rules::{
    cards::{CorpEffect, Orders, TurnQuestion},
    observation::Interaction,
};

fn copy(id: PrintId, uid: String) -> Seen {
    Seen {
        id: Some(id),
        uid,
        ..Default::default()
    }
}

pub(super) fn recycler(d: &Definition) -> Option<usize> {
    d.archive_recovery().map(|(_, n)| usize::from(n))
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum DrawPurpose {
    Optional,
    BreakWithdrawalCycle,
}

impl Seat<'_> {
    /// A free draw can remove cover from a known winning access. Compare
    /// single access and the Runner's current multiaccess separately.
    pub(super) fn exposes_top(&self, draw: usize) -> bool {
        let known = self.memory.knowledge.depths();
        if known.len() <= draw {
            return false;
        }
        let points = |start: usize, width: usize| {
            known[start..]
                .iter()
                .take(width)
                .flatten()
                .filter_map(|&id| crate::prizes::prize(id, false))
                .sum::<usize>() as i64
        };
        let r = &self.view.runner;
        let width = self.installed_accesses("rd") as usize;
        if ![1, width]
            .into_iter()
            .any(|n| !near_win(r, points(0, n)) && near_win(r, points(draw, n)))
        {
            return false;
        }
        let guard = self.guard(self.server("rd"), self.credits);
        !guard.stop && guard.tax <= self.contest_bank(3) as f64
    }

    fn draw_after_look(&self) -> Option<u8> {
        let focus = self.view.focus.as_ref()?;
        let d = rules(focus)?;
        d.order_rule?;
        let site = self
            .view
            .servers
            .iter()
            .find(|site| site.root_contents().any(|p| p.uid == focus.uid))?;
        d.draw_after_look(!site.ice.is_empty())
    }

    pub(super) fn optional_draw(&self, offer: &Offer) -> Option<bool> {
        // Looking at R&D and drawing after the look are separate questions.
        // Only the offered branch determines how many cards it will draw.
        let Some(Interaction::OptionalDraw(n)) = offer.interaction else {
            return None;
        };
        let mandatory = i64::from(matches!(offer.question, Some(TurnQuestion::Draw(_))));
        Some(self.safe_optional_draw(n, mandatory))
    }

    pub(crate) fn safe_optional_draw(&self, n: u8, mandatory: i64) -> bool {
        self.safe_draw(n, mandatory, DrawPurpose::Optional)
    }

    pub(super) fn safe_draw_for_protection(&self) -> bool {
        self.safe_draw(1, 0, DrawPurpose::BreakWithdrawalCycle)
    }

    fn safe_draw(&self, n: u8, mandatory: i64, purpose: DrawPurpose) -> bool {
        let count = i64::from(n);
        let c = &self.view.corp;
        let room = c.limit - c.hand_size as i64 - mandatory;
        if c.deck <= count + mandatory || (mandatory > 0 && room < count) {
            return false;
        }
        // Leave a cover card above a known winning access. At turn start
        // compare after accounting for the mandatory draw as well.
        if self
            .memory
            .knowledge
            .prefix()
            .nth((count + mandatory) as usize)
            .and_then(|id| crate::prizes::prize(id, false))
            .is_some_and(|n| self.view.runner.points + n as i64 >= self.view.runner.goal)
        {
            return false;
        }
        let seeking_protection = purpose == DrawPurpose::BreakWithdrawalCycle;
        if !seeking_protection && room >= count && c.deck > 5 {
            return true;
        }
        let Some(pool) = self.remaining_corp_deck() else {
            return !seeking_protection;
        };
        if seeking_protection && !pool.keys().any(|&id| race::answer(id)) {
            return false;
        }
        let agendas = pool
            .iter()
            .filter(|(id, _)| id.card().kind == Kind::Agenda)
            .map(|(_, n)| i64::from(*n))
            .sum::<i64>();
        // Repeated withdrawals consume every mandatory draw. With no agendas
        // left to expose, spend the extra buffer to look for protection.
        // The scoring turn and its mandatory draw are still reserved.
        if c.deck <= count + 2 && !(seeking_protection && agendas == 0) {
            return false;
        }
        if room < count
            && (self.hand.iter().any(agenda) || self.clicks == 0)
            && agendas * (3 + self.pressure_on_draw()) >= c.deck
        {
            return false;
        }
        true
    }
    fn pressure_on_draw(&self) -> i64 {
        let pressure = |name| {
            let seen = self.installed_accesses(name) > 1.;
            let listed =
                self.memory
                    .knowledge
                    .expected_extra_accesses(self.view, self.opponent, name)
                    > 0.;
            i64::from(seen) + i64::from(listed)
        };
        pressure("hq") - pressure("rd")
    }
    fn safe_for_discard(&self) -> bool {
        let mut agendas = 0;
        let mut hidden = 0;
        for c in self.view.corp.discard.iter().filter(agenda) {
            agendas += 1;
            hidden += usize::from(c.facedown_in_archives);
        }
        self.view
            .servers
            .iter()
            .flat_map(Server::root_contents)
            .filter_map(|p| p.rezzed_text())
            .any(|d| {
                recycler(d).is_some_and(|n| n > agendas)
                    || recycle::capacity(d).is_some_and(|n| usize::from(n) > hidden)
            })
            || self.guard(self.server("archives"), self.credits).stop
    }
    fn research_value(&self, p: &Seen, hand: &[Seen]) -> i64 {
        let Some(id) = p.id else {
            return 0;
        };
        let face = id.card();
        let held = hand.iter().any(|t| t.id == Some(id));
        let roots = || self.view.servers.iter().flat_map(Server::root_contents);
        let installed = roots().any(|t| t.id == Some(id));
        if face.unique && (held || installed) {
            return 0;
        }
        let count = hand.iter().filter(agenda).count();
        let target = roots().any(agenda);
        if agenda(p) {
            return if count > 0 || target {
                -left(p) - self.pressure_on_draw()
            } else {
                14 - left(p)
            };
        }
        let price = i64::from(face.cost.unwrap_or_default());
        if let Some(d) = rules(p) {
            if !held && !installed && d.first_agenda_damage(0).is_some() {
                return 12;
            }
            if recycle::capacity(d).is_some() {
                let fuel = count
                    + self
                        .view
                        .corp
                        .discard
                        .iter()
                        .filter(|t| t.facedown_in_archives && agenda(*t))
                        .count();
                return if !held && (target || count > 0) && fuel > usize::from(!target) {
                    10
                } else {
                    3
                };
            }
            if recycler(d).is_some() {
                return if count > 0 { 10 } else { 5 };
            }
            let payout = trace7_rules::cards::effects(id, trace7_rules::cards::Event::TurnStarted)
                .any(|e| matches!(e, Effect::Take(_)));
            if income(d) || payout || face.has_subtype("transaction") {
                return if self.credits < 5 && price <= self.credits {
                    13
                } else {
                    6
                };
            }
        }
        if face.kind == Kind::Ice {
            let need = !hand
                .iter()
                .any(|c| printed(c).is_some_and(|f| f.kind == Kind::Ice))
                && self
                    .view
                    .servers
                    .iter()
                    .any(|s| matches!(s.id.as_str(), "hq" | "rd") && s.ice.is_empty());
            return if need && price <= self.credits { 9 } else { 4 };
        }
        if held { 1 } else { 2 }
    }

    fn research_finish(&self, hand: &[Seen], trashed: Option<&Seen>) -> i64 {
        let candidate = Seat {
            hand,
            estimates: Default::default(),
            new_server: Server::default(),
            ..*self
        };
        if candidate.funded_from_hand() {
            return 100;
        }
        let fuel = self
            .view
            .corp
            .discard
            .iter()
            .filter(|p| p.facedown_in_archives && agenda(*p))
            .count()
            + usize::from(trashed.is_some_and(agenda));
        let mut tools = Vec::new();
        for p in self
            .view
            .servers
            .iter()
            .flat_map(Server::root_contents)
            .filter(|p| !p.suppressed)
        {
            if let Some(cap) = rules(p).and_then(recycle::capacity) {
                tools.push((
                    usize::from(cap),
                    0,
                    if p.rezzed { 0 } else { defense::fee(p) },
                ));
            }
        }
        for p in hand {
            if let Some(cap) = rules(p).and_then(recycle::capacity) {
                tools.push((
                    usize::from(cap),
                    1,
                    i64::from(printed(p).and_then(|f| f.cost).unwrap_or_default()),
                ));
            }
        }
        let agendas = hand.iter().filter(agenda).count();
        let installed = self
            .view
            .servers
            .iter()
            .flat_map(Server::root_contents)
            .filter(agenda)
            .map(|p| (p, false));
        let held = hand.iter().filter(agenda).map(|p| (p, true));
        let points = installed
            .chain(held)
            .filter_map(|(p, install)| {
                if install && self.blocks_same_turn_score(p) {
                    return None;
                }
                let need = left(p);
                let clicks = self.clicks - i64::from(install);
                let available = fuel + agendas - usize::from(install);
                let ready = need <= clicks.min(self.credits)
                    || tools.iter().any(|&(cap, actions, cost)| {
                        let left = (need - cap.min(available) as i64).max(0);
                        left + actions <= clicks && left + cost <= self.credits
                    });
                if ready {
                    Some(i64::from(p.id?.card().points?))
                } else {
                    None
                }
            })
            .max()
            .unwrap_or_default();
        if near_win(&self.view.corp, points) {
            100
        } else {
            10 * points
        }
    }

    /// An install granted from R&D can receive the larger advancement
    /// award for avoiding HQ. Leave both the activation clicks and the
    /// funding for the room. Otherwise it is ordinary board development.
    pub(crate) fn top_install_priority(&self, a: &Offer) -> Option<i64> {
        use trace7_rules::cards::Origin;
        let [Effect::Corp(CorpEffect::Orders(Orders::InstallFrom(Origin::Top(count))))] =
            a.direct_ability()?.effects()
        else {
            return None;
        };
        let c = &self.view.corp;
        if self.memory.knowledge.declined_install(self.view.turn) || c.deck == 0 {
            return Some(-10);
        }
        if c.deck <= 2 && self.hand.iter().any(agenda) {
            return Some(10);
        }
        let clicks = self.clicks - a.click_cost.max(1);
        let cash = self.credits - cost(a);
        let mut unfunded = false;
        if !c.installed_hq {
            for site in self
                .view
                .servers
                .iter()
                .filter(|s| remote(s) && !s.root_contents().any(agenda))
            {
                for q in site
                    .root_contents()
                    .filter_map(|p| score::local_placement(p, false))
                {
                    // Without a reveal, price a typical four-advance
                    // agenda. A known prefix must offer a real score.
                    if !q.finishes(4, 2, cash) {
                        unfunded = true;
                    } else if clicks >= 2 {
                        let known = self.memory.knowledge.depths();
                        if (0..(*count as usize).min(c.deck as usize)).any(|i| {
                            known
                                .get(i)
                                .copied()
                                .flatten()
                                .is_none_or(|id| self.top_score(id, site, clicks, cash).is_some())
                        }) {
                            return Some(285);
                        }
                    }
                }
            }
        }
        Some(if unfunded { 20 } else { 82 })
    }

    fn placement_from_top(&self) -> bool {
        use trace7_rules::cards::Origin;
        self.view.corp.identity_counters.power > 0
            && self
                .view
                .corp
                .active_identity
                .and_then(definition)
                .is_some_and(|d| {
                    d.abilities.iter().flat_map(|a| a.effects()).any(|e| {
                        matches!(
                            e,
                            Effect::Corp(CorpEffect::Orders(Orders::InstallFrom(Origin::Top(_))))
                        )
                    })
                })
            && self
                .view
                .servers
                .iter()
                .flat_map(Server::root_contents)
                .any(|p| score::local_placement(p, self.view.corp.installed_hq).is_some())
    }

    /// Within the known part of a legal look, compare funded completions
    /// with the agenda we could score from hand or board. The actual
    /// picker and destination menu reprice the same search after payment.
    pub(super) fn place_known_agenda(&self, current: Option<&score::Line>) -> Option<plans::Award> {
        use trace7_rules::cards::Origin;
        if self.level != ARCHITECT || self.memory.knowledge.declined_install(self.view.turn) {
            return None;
        }
        let known = self.memory.knowledge.depths();
        self.view.offers.iter().enumerate().find_map(|(index, a)| {
            let [Effect::Corp(CorpEffect::Orders(Orders::InstallFrom(Origin::Top(n))))] =
                a.direct_ability()?.effects()
            else {
                return None;
            };
            if !legal(a) {
                return None;
            }
            known
                .iter()
                .take(*n as usize)
                .flatten()
                .flat_map(|&id| {
                    self.scoring_rooms().filter_map(move |site| {
                        self.top_score(
                            id,
                            site,
                            self.clicks - a.click_cost.max(1),
                            self.credits - cost(a),
                        )
                        .filter(|(wins, quality)| {
                            *wins || current.is_none_or(|line| quality.0 > line.quality.0)
                        })
                    })
                })
                .max()
                .map(|(wins, q)| plans::Award::score(index, q.0, wins).position(q.1))
        })
    }

    pub(super) fn research_choice(&self, a: &Offer) -> Option<i64> {
        if let Some(TurnQuestion::Instruction(Effect::Corp(CorpEffect::Orders(Orders::Look(n))))) =
            a.question
        {
            let useful = n > 0 && self.view.corp.deck > 0;
            return Some(if a.answer? == useful { 120 } else { 0 });
        }
        if self.level != ARCHITECT {
            return None;
        }
        let focus = self.view.focus.as_ref().and_then(rules);
        if matches!(a.question, Some(TurnQuestion::Draw(_)))
            && let Some(yes) = a.answer
            && self.view.active.is_corp()
        {
            let prefix = self.memory.knowledge.prefix().take(3).collect::<Vec<_>>();
            if let [_, second, third] = prefix.as_slice()
                && third.card().kind == Kind::Agenda
                && second.card().kind != Kind::Agenda
                && !self.guard(self.server("rd"), self.credits).stop
            {
                return Some(if yes { 0 } else { 120 });
            }
        }
        let position = a.deck_position?;
        let p = copy(a.id?, format!("look:{position}"));
        let mut hand = self
            .hand
            .iter()
            .filter_map(|p| Some(copy(p.id?, p.uid.clone())))
            .collect::<Vec<_>>();
        match a.pick_purpose {
            Some(PickPurpose::Trash) if focus.is_some_and(|d| d.start_filter().is_some()) => {
                hand.extend(self.view.offers.iter().filter_map(|t| {
                    let pos = t.deck_position?;
                    if pos == position {
                        return None;
                    }
                    Some(copy(t.id?, format!("look:{pos}")))
                }));
                let risk = if agenda(&p) && !self.safe_for_discard() {
                    60 + crate::prizes::prize(a.id?, true).unwrap_or(0) as i64
                } else {
                    0
                };
                Some(self.research_finish(&hand, Some(&p)) - risk - self.research_value(&p, &hand))
            }
            Some(PickPurpose::Order) => {
                // Leave the highest-value affordable scoring target beneath
                // the optional and mandatory draws for an install from R&D.
                let draws = self.view.active.is_corp() && self.draw_after_look().is_some();
                if draws && self.placement_from_top() {
                    let face = a.id?.card();
                    return Some(
                        if rules(a).and_then(Definition::draw_for_agenda).is_some() {
                            1
                        } else if rules(a).and_then(Definition::outside_hq_reward).is_some() {
                            2
                        } else {
                            7 - i64::from(face.points.unwrap_or_default())
                        },
                    );
                }
                let prior = self.memory.knowledge.ordering_prefix();
                hand.extend(
                    prior
                        .iter()
                        .enumerate()
                        .map(|(i, &id)| copy(id, format!("prior:{i}"))),
                );
                if !draws {
                    return Some(if agenda(&p) {
                        -20 - crate::prizes::prize(a.id?, false).unwrap_or_default() as i64
                    } else {
                        self.research_value(&p, &hand)
                    });
                }
                let pull = prior.is_empty()
                    && agenda(&p)
                    && !self.guard(self.server("rd"), self.credits).stop
                    && (self
                        .view
                        .offers
                        .iter()
                        .filter(|a| a.deck_position.is_some() && agenda(*a))
                        .count()
                        > 1
                        || self.pressure_on_draw() < 0
                        || self.guard(self.server("hq"), self.credits).stop);
                let rating = if pull {
                    19 - left(&p)
                } else {
                    self.research_value(&p, &hand)
                };
                hand.push(p);
                Some(rating + self.research_finish(&hand, None))
            }
            _ => None,
        }
    }
}

impl Seat<'_> {
    /// The last few credits of a rez matter when they actually
    /// protect a prize. A larger hand cannot substitute for that
    /// payment. Requote after each benefit of a repeated operation.
    pub(crate) fn draw_over_income(
        &self,
        source: Option<PrintId>,
        credits: i16,
        cards: u8,
    ) -> bool {
        let c = &self.view.corp;
        if !self.safe_optional_draw(cards, 0) {
            return false;
        }
        if credits <= 0 {
            return true;
        }
        c.hand_size as i64 + i64::from(cards) <= c.limit + self.remote_draw_room(source)
            && self.credits >= 4 + i64::from(cards)
            && self.funding_threshold(self.credits, credits.into()) < 0.25
    }

    pub(super) fn corp_refill_mode(&self, id: PrintId, mode: &str) -> Option<i64> {
        use trace7_rules::cards::{
            effects,
            orders::{Rule, modes::Benefit},
        };
        let d = definition(id)?;
        let (credits, cards, draw) = if let Some(Rule::Modes(menu)) = d.order_rule
            && menu.public_trigger.is_none()
            && id.card().kind == Kind::Operation
        {
            let credits = i16::try_from(crate::income::mode_credits(menu)?).ok()?;
            let cards = menu
                .rows
                .iter()
                .filter_map(|r| match r.1 {
                    Benefit::Draw(n) => Some(n),
                    _ => None,
                })
                .max()?;
            let row = menu.rows.iter().find(|r| r.0.name() == mode)?;
            match row.1 {
                Benefit::Clicks(1..) => return Some(130),
                Benefit::Draw(_) => (credits, cards, true),
                Benefit::Credits(_) => (credits, cards, false),
                _ => return None,
            }
        } else {
            if !matches!(mode, "draw" | "gain" | "gain-draw" | "draw-gain") {
                return None;
            }
            let (credits, cards, both) = d
                .play
                .iter()
                .copied()
                .chain(d.triggers.iter().flat_map(|t| effects(id, t.on)))
                .find_map(|e| match e {
                    Effect::GainOrDraw {
                        chooser,
                        credits,
                        cards,
                        both_if_tagged,
                    } if chooser.is_corp() => Some((credits, cards, both_if_tagged)),
                    _ => None,
                })?;
            if !id.card().side.is_corp() {
                // Here the Runner receives the benefit.
                return Some(if mode == "draw" { 30 } else { 10 });
            }
            if matches!(mode, "gain-draw" | "draw-gain") {
                return both.then(|| {
                    if self.safe_optional_draw(cards, 0) {
                        120
                    } else {
                        0
                    }
                });
            }
            (credits, cards, mode == "draw")
        };
        Some(if draw == self.draw_over_income(Some(id), credits, cards) {
            100
        } else {
            10
        })
    }
}
