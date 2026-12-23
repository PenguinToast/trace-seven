//! Score windows, central pressure and damage races from the Corp's seat.
use super::*;
mod breach;
mod choices;
mod contest;
mod decoy;
mod defense;
mod horizon;
mod schedule;
mod score;
#[cfg(test)]
mod tests;

fn campaign(action: &Offer) -> bool {
    action.id.is_some_and(|id| {
        trace7_rules::cards::effects(id, trace7_rules::cards::Event::TurnStarted)
            .any(|e| matches!(e, Effect::Take(_)))
    })
}

fn tag_offer(d: &Definition) -> Option<i64> {
    d.ai.iter().find_map(|h| match h {
        Hint::TagUnlessPay(n) => Some(i64::from(*n)),
        _ => None,
    })
}

fn tag_score(card: &Seen) -> bool {
    rules(card).is_some_and(|d| {
        d.ai.iter()
            .any(|h| matches!(h, Hint::ScoreDamageIfTagged(_)))
    })
}

fn remote(s: &Server) -> bool {
    !matches!(s.id.as_str(), "hq" | "rd" | "archives")
}
fn legal(action: &Offer) -> bool {
    !action.secondary && !action.play_warning && !action.early_answer
}
fn left(p: &Seen) -> i64 {
    (p.advancement
        .or_else(|| printed(p)?.advancement.map(i64::from))
        .unwrap_or(0)
        - p.counters.advancement)
        .max(0)
}

impl Seat<'_> {
    pub(super) fn corp_plan(&self) -> Option<usize> {
        if self.view.run.is_some() || self.view.heist || self.view.mission {
            return None;
        }
        if self.view.phase == "choice" {
            return (self.level > APPRENTICE)
                .then(|| self.damage_mode())
                .flatten();
        }
        if !self.view.active.is_corp() || self.view.phase != "action" {
            return None;
        }
        if self.level == APPRENTICE {
            return self.development();
        }
        let score = self.fast_score();
        if let Some(choice) = &score
            && choice.wins
        {
            return Some(choice.action);
        }
        self.damage_plan()
            .or_else(|| score.map(|s| self.tag_before_scoring(&s).unwrap_or(s.action)))
            .or_else(|| self.stage_grid())
            .or_else(|| self.scoring_schedule())
            .or_else(|| self.development())
    }

    pub(super) fn corp_target(&self, action: &Offer) -> Option<String> {
        if !self.corp()
            || !matches!(action.kind, "play" | "ability")
            || self.level == APPRENTICE
            || !score::placement(action)
        {
            return None;
        }
        let choice = self.fast_score()?;
        (self.view.offers[choice.action].card == action.card && !choice.installing)
            .then(|| choice.target.to_owned())
    }

    fn cash_gain(&self, a: &Offer) -> i64 {
        if !legal(a) {
            return 0;
        }
        if a.kind == "credit" {
            return 1;
        }
        if a.click_cost > 1 {
            return 0;
        }
        let Some(d) = rules(a) else { return 0 };
        if a.kind == "ability" {
            let counter = self
                .view
                .servers
                .iter()
                .flat_map(|s| &s.root)
                .find(|p| Some(&p.uid) == a.card.as_ref())
                .map_or(0, |p| p.counters.credit);
            return d
                .ai
                .iter()
                .find_map(|h| match *h {
                    Hint::EconomyAction { mode, payout } if mode == a.ability_mode => {
                        Some(match payout {
                            Payout::Fixed(n) => i64::from(n),
                            Payout::TakeAllPlus(n) => counter + i64::from(n),
                            Payout::FromCounters(n) => counter.min(i64::from(n)),
                        })
                    }
                    _ => None,
                })
                .unwrap_or_default()
                - cost(a);
        }
        if a.kind != "play"
            || a.server.is_some()
            || !printed(a).is_some_and(|p| p.kind == Kind::Operation && !p.has_subtype("terminal"))
        {
            return 0;
        }
        let mut gain = 0;
        for e in d.play {
            match *e {
                Effect::Gain(n) => gain += i64::from(n),
                Effect::Draw(_) | Effect::GainAndDraw { .. } | Effect::LoseClick => return 0,
                _ => (),
            }
        }
        for h in d.ai {
            match *h {
                Hint::IncomePerRunnerCard => gain = self.view.runner.hand_size as i64,
                Hint::Refill {
                    credits,
                    draw: 0,
                    lose_click: false,
                } => gain = gain.max(i64::from(credits)),
                Hint::Refill { .. } => return 0,
                _ => (),
            }
        }
        (gain - cost(a)).max(0)
    }
}

impl Seat<'_> {
    fn delayed_advances(&self) -> i64 {
        if self.level == APPRENTICE {
            0
        } else {
            self.hand
                .iter()
                .filter_map(rules)
                .filter(|d| {
                    d.play
                        .iter()
                        .any(|e| matches!(e, Effect::AdvancePrevious(_)))
                })
                .count() as i64
        }
    }

    pub(super) fn advance(&self, action: &Offer) -> i64 {
        let target = self
            .view
            .servers
            .iter()
            .flat_map(|s| &s.root)
            .find(|p| action.card.as_deref() == Some(&p.uid));
        let Some(p) = target else {
            return 155;
        };
        let left = left(p);
        let points = printed(p).and_then(|c| c.points).unwrap_or(0) as i64;
        let closes = left <= self.clicks.min(self.credits);
        let wins = near_win(&self.view.corp, points);
        // Keep the identity of an unrevealed agenda concealed when next
        // turn already supplies enough advances. Never assume an unseen draw.
        let hidden = self.opponent.is_some()
            && self.view.corp.deck > 0
            && !p.rezzed
            && p.counters.advancement == 0
            && left <= 3
            && self.bank().refund == 0;
        if left <= 0 {
            return 0;
        }
        if !closes && (p.installed_this_turn || hidden) && left <= 3 + self.delayed_advances() {
            return self.advance_for_followup(p).unwrap_or(0);
        }
        // Concentrate advances instead of splitting them across remotes.
        if p.cannot_score {
            return 34;
        }
        if closes && self.lethal_score(p) {
            308
        } else if closes && wins {
            300
        } else if closes {
            195 + points - left
        } else {
            152 + (points - left).clamp(-12, 10)
        }
    }

    pub(super) fn purge(&self) -> i64 {
        if self.level != ARCHITECT || self.view.servers.iter().any(|s| s.root.iter().any(agenda)) {
            return 0;
        }
        if self.opponent.is_none() {
            // Unlisted games value a visible Conduit, without assigning
            // speculative value to unrelated virus counters.
            let count = self
                .rig()
                .find(|p| p.id.is_some_and(|id| id.name() == "conduit"))
                .map_or(0, |p| p.counters.virus);
            return match count {
                4.. if !self.view.mission => 106,
                3.. => 76,
                _ => 0,
            };
        }
        if let Some(score) = self.purge_multiaccess() {
            return score;
        }
        let viruses = self.rig().map(|p| p.counters.virus).sum::<i64>();
        if viruses >= 5 || viruses >= 3 && near_win(&self.view.runner, 2) {
            102
        } else {
            0
        }
    }

    fn credit_priority(&self) -> i64 {
        let hard = self.level == ARCHITECT;
        let ceiling = if hard { 14 } else { 9 };
        let mut spending = 5;
        let mut defense = 0;
        let mut deployed = false;
        for s in &self.view.servers {
            let local = s.ice.iter().map(defense::fee).sum::<i64>();
            if let Some(p) = s.root.iter().find(|p| agenda(*p)) {
                if self.opponent.is_some()
                    && self.view.corp.deck > 0
                    && self.clicks > 0
                    && !p.cannot_score
                {
                    let remaining = left(p);
                    let actions = remaining - self.delayed_advances().min(remaining / 2);
                    let bank = self.credits + self.clicks - self.guard(s, i64::MAX / 2).paid;
                    let earning = self.start_income();
                    let need = (actions - (3 - actions) - earning).max(0);
                    if remaining > 0 && actions <= 3 && bank == need {
                        return 81;
                    }
                }
                if self.credits < local {
                    return 72;
                }
                deployed = true;
            }
            defense += local;
            for p in &s.root {
                if agenda(p) {
                    spending = spending.max(left(p))
                }
                if printed(p).is_some_and(|c| c.kind == Kind::Upgrade) {
                    defense += defense::fee(p)
                }
            }
        }
        for p in self.hand {
            if agenda(p) {
                spending = spending.max(left(p))
            }
            let Some(c) = printed(p) else { continue };
            if c.kind != Kind::Operation
                || !rules(p).is_some_and(|d| {
                    d.ai.iter().any(|h| {
                        matches!(
                            h,
                            Hint::Refill {
                                credits: 1..,
                                draw: 0,
                                lose_click: false
                            }
                        )
                    })
                })
            {
                continue;
            }
            let cost = i64::from(c.cost.unwrap_or(0));
            if hard && self.clicks >= 2 && !deployed && self.credits + 1 == cost {
                return 82;
            }
            spending = spending.max(cost);
        }
        let target = if self.practice && self.level > APPRENTICE {
            ceiling.min(spending + defense)
        } else {
            ceiling
        };
        if self.credits < 3 {
            68
        } else if self.credits < 5 {
            50
        } else if self.credits < target {
            33
        } else {
            8
        }
    }

    fn draw_priority(&self, hand_size: i64) -> i64 {
        let corp = &self.view.corp;
        if corp.deck <= 1 {
            return 0;
        }
        let count = self.hand.iter().filter(agenda).count();
        let space = hand_size < corp.limit;
        let deployed = self.view.servers.iter().any(|s| s.root.iter().any(agenda));
        if !deployed && space {
            if self.level == ARCHITECT
                && self.credits >= 5
                && corp.deck > 6
                && count > 0
                && let Some(hq) = self.view.servers.iter().find(|s| s.id == "hq")
            {
                let draws = self.installed_accesses("hq") as usize;
                let (hit, win) = self.hq_risk(None, draws);
                if hit >= 0.75 || win >= 0.5 {
                    let cover = self.guard(hq, self.credits);
                    if !cover.stop
                        && cover.tax <= self.view.runner.credits as f64
                        && (cover.tax < 4. || draws > 1)
                    {
                        return 74;
                    }
                }
            }
            if count == 0 {
                return 47;
            }
        }
        // A final draw cannot dilute HQ when those cards must be discarded
        // before the Runner's first action. Keep time to play what we find.
        if self.opponent.is_some()
            && !space
            && 2 * count as i64 >= corp.limit
            && self.clicks <= hand_size - corp.limit + 1
        {
            return 0;
        }
        if hand_size < 3 {
            38
        } else if self.credits >= if self.level == ARCHITECT { 14 } else { 9 }
            && corp.deck > 6
            && !self
                .memory
                .knowledge
                .top()
                .is_some_and(|id| id.card().kind == Kind::Agenda)
        {
            14
        } else {
            0
        }
    }

    fn income_priority(&self, a: &Offer, d: &Definition) -> i64 {
        use trace7_rules::cards::Cost;
        if self.clicks == 0 {
            return 0;
        }
        let Some((mode, payout)) = d.ai.iter().find_map(|h| match *h {
            Hint::EconomyAction { mode, payout } => Some((mode, payout)),
            _ => None,
        }) else {
            return 0;
        };
        // A cash estimate is for one repeatable mode. When the actual menu
        // offers a larger payout for more power, price that activation too.
        if a.kind == "ability"
            && let Some(ability) = d.abilities.iter().find(|ability| {
                ability.mode.and_then(|m| m.id) == a.ability_mode
                    && matches!(ability.cost, Cost::ClickPower(_))
            })
            && let Payout::Fixed(ordinary) = payout
            && let [Effect::Gain(n), ..] = ability.effects()
        {
            if self.credits >= 12 {
                return 10;
            }
            return if *n > i16::from(ordinary) { 140 } else { 130 };
        }
        if a.kind == "ability" && a.ability_mode != mode {
            return 0;
        }
        if self.credits < if self.level == ARCHITECT { 14 } else { 9 } {
            84
        } else if self.credits < 16 {
            36
        } else {
            9
        }
    }

    fn tag_payoffs(&self) -> bool {
        // Deliberately match the policy's deck archetype rather than all
        // operations requiring a tag. Some payoffs work without one.
        let rewards = self
            .own
            .into_iter()
            .flat_map(|list| list.iter())
            .filter(|(id, _)| {
                matches!(
                    id.name(),
                    "scorched_earth"
                        | "closed_accounts"
                        | "boom"
                        | "high_profile_target"
                        | "psychographics"
                        | "traffic_accident"
                        | "backroom_machinations"
                        | "bigger_picture"
                        | "end_of_the_line"
                        | "greasing_the_palm"
                        | "hypoxia"
                        | "ip_enforcement"
                        | "predictive_planogram"
                        | "retribution"
                        | "shipment_from_vladisibirsk"
                        | "trust_operation"
                        | "unleash"
                )
            })
            .map(|(_, count)| usize::from(*count))
            .sum::<usize>();
        rewards >= 2
    }

    fn tag_setup_priority(&self) -> i64 {
        if self.tag_payoffs() { 100 } else { 20 }
    }

    fn tag_before_scoring(&self, line: &score::Line<'_>) -> Option<usize> {
        if self.level != ARCHITECT || line.installing || line.wins || self.view.runner.tags > 0 {
            return None;
        }
        let target = self
            .view
            .servers
            .iter()
            .flat_map(|s| &s.root)
            .find(|p| p.uid == line.target && tag_score(p))?;
        let remaining = left(target);
        self.view.offers.iter().position(|a| {
            a.kind == "play"
                && legal(a)
                && rules(a).and_then(tag_offer).is_some()
                && remaining + a.click_cost.max(1) <= self.clicks
                && remaining + cost(a) <= self.credits
        })
    }

    // A tag that can be bought off only pays for itself with a follow-up.
    // The lethal search already evaluated forced tags and damage together.
    fn tag_offer_priority(&self, a: &Offer, avoid: i64) -> i64 {
        if let Some(hit) = self.hand.iter().find(|p| {
            rules(p).is_some_and(|d| d.ai.iter().any(|h| matches!(h, Hint::TaggedDamage { .. })))
        }) && self.tag_payoffs()
        {
            let combo = cost(a) + printed(hit).and_then(|c| c.cost).map_or(0, i64::from);
            return if self.credits >= combo { 180 } else { 30 };
        }
        if self.view.runner.tags > 0 {
            return 0;
        }
        let trash = self
            .hand
            .iter()
            .filter_map(rules)
            .any(|d| matches!(d.play, [Effect::TrashProgramOrHardware]));
        if self.level == ARCHITECT
            && self.view.corp.identity.is_some_and(|id| {
                trace7_rules::cards::effects(id, trace7_rules::cards::Event::FirstTag)
                    .any(|e| matches!(e, Effect::GainOrDraw { credits: 1.., .. }))
            })
        {
            let follow = trash
                && self.clicks >= 2
                && self.view.rig.iter().any(|p| {
                    printed(p).is_some_and(|f| matches!(f.kind, Kind::Hardware | Kind::Program))
                });
            return if self.credits >= avoid || follow {
                100
            } else {
                0
            };
        }
        let setup = trash
            || self
                .view
                .servers
                .iter()
                .flat_map(|s| &s.root)
                .find(agenda)
                .is_some_and(tag_score);
        if self.credits > cost(a) && setup {
            100
        } else {
            0
        }
    }

    fn development_rank(&self, a: &Offer) -> i64 {
        if !legal(a) {
            0
        } else {
            match a.kind {
                "advance" if !agenda(a) => self.advance_decoy(a),
                "play" if a.id.is_some_and(|id| id.name() == "hansei_review") => {
                    // The operation itself leaves HQ before the trash. An empty
                    // hand is safe, but a hand of agendas needs a spare first.
                    if self.level == ARCHITECT
                        && self.hand.len() > 1
                        && self
                            .hand
                            .iter()
                            .all(|p| Some(&p.uid) == a.card.as_ref() || agenda(p))
                    {
                        0
                    } else if self.credits < 12 {
                        90
                    } else {
                        45
                    }
                }
                "end-turn" => 0,
                "credit" => self.credit_priority(),
                "trash-resource" => {
                    if self.level == ARCHITECT && self.credits > 5 {
                        52
                    } else {
                        0
                    }
                }
                "draw" => self.draw_priority(self.hand.len() as i64),
                "play"
                    if printed(a).is_some_and(|f| f.kind == Kind::Operation)
                        && rules(a).is_some_and(|d| {
                            d.ai.iter().any(|h| {
                                matches!(
                                    h,
                                    Hint::FlexibleIncome
                                        | Hint::Refill {
                                            credits: 1..,
                                            draw: 0,
                                            lose_click: false
                                        }
                                )
                            })
                        }) =>
                {
                    if self.credits < 12 {
                        90
                    } else {
                        45
                    }
                }
                "rez" | "ability" => rules(a)
                    .filter(|d| income(d))
                    .map_or_else(|| self.rank(a), |d| self.income_priority(a, d)),
                _ => self.rank(a),
            }
        }
    }

    /// Keep comparable scores for operations, protection, and asset
    /// development. Apply the caller's variation only after the complete
    /// menu is evaluated. Urgent tactical decisions precede this pass.
    fn development(&self) -> Option<usize> {
        let actions = &self.view.offers;
        let funded = (self.level > APPRENTICE)
            .then(|| self.funded_defense())
            .flatten();
        let mut ranks = Vec::with_capacity(actions.len());
        for (i, a) in actions.iter().enumerate() {
            if legal(a)
                && a.kind == "play"
                && let Some(face) = printed(a).filter(|f| f.kind == Kind::Ice)
            {
                let site = self.server(a.server.as_deref().unwrap_or_default());
                ranks.push(self.ice_install(a, face, site));
                continue;
            }
            let rank = self.development_rank(a);
            let value = if let Some((index, priority)) = funded
                && i == index
            {
                priority.max(rank)
            } else {
                rank
            };
            ranks.push(value as f64 / 10.);
        }
        let best = (0..ranks.len())
            .rev()
            .max_by(|&i, &j| ranks[i].total_cmp(&ranks[j]))?;
        if ranks[best] <= 0. {
            return None;
        }
        if let Some(draw) = self.draw_before_plan(best, &ranks) {
            return Some(draw);
        }
        Some(self.vary_scored(best, |i| ranks[i]))
    }

    /// When one spare click will become a draw, draw before committing
    /// to a destination. Price only plays known now. Duplicate destinations
    /// and copies of the same ice do not represent independent commitments.
    fn draw_before_plan(&self, best: usize, scores: &[f64]) -> Option<usize> {
        use trace7_rules::cards::Condition;
        let offers = &self.view.offers;
        let plan = &offers[best];
        if self.opponent.is_none()
            || self.clicks < 2
            || self.view.corp.deck <= 6
            || scores[best] >= 12.
            || plan.kind != "play"
            || plan.click_cost >= self.clicks
            || agenda(plan)
            || self.view.servers.iter().any(|s| s.root.iter().any(agenda))
            || self
                .memory
                .knowledge
                .top()
                .is_some_and(|p| p.card().kind == Kind::Agenda)
            || self.clicks == 2 && self.view.runner.tags > 0
        {
            return None;
        }
        let draw = offers.iter().position(|a| a.kind == "draw" && legal(a))?;
        let room = self.view.corp.limit - self.hand.len() as i64;
        let agendas = self.hand.iter().filter(agenda).count();
        if room < -1 || (agendas >= 2 && room <= 0) {
            return None;
        }
        let installed = printed(plan)?;
        let income = |a: &Offer| {
            rules(a).and_then(|d| {
                d.ai.iter().find_map(|h| match *h {
                    Hint::Refill {
                        credits: n @ 1..,
                        draw: 0..=1,
                        ..
                    } => Some(i64::from(n)),
                    _ => None,
                })
            })
        };
        // First-action operations disappear from the menu after a draw.
        // Only schedule a transaction whose credit gain we can account for.
        let first_only =
            |a: &Offer| rules(a).is_some_and(|d| d.requires.contains(&Condition::FirstAction));
        if first_only(plan) || (installed.kind == Kind::Operation && income(plan).is_none()) {
            return None;
        }
        let dest = plan.server.as_deref().unwrap_or_default();
        let fee = if installed.kind == Kind::Ice {
            i64::from(installed.cost?)
        } else {
            0
        };
        if agendas > 0
            && self.clicks == 2
            && installed.kind == Kind::Ice
            && remote(self.server(dest))
        {
            return None;
        }
        // Protect against an immediate win before looking for a better
        // layer. A bonus access on its own does not make a draw unsafe.
        if self.urgent_central(dest) {
            return None;
        }

        let mut seen = Vec::new();
        let (mut played, mut spent, mut cash) = (0, 0, self.credits);
        for i in std::iter::once(best).chain(0..offers.len()) {
            let a = &offers[i];
            if i != best && (scores[i] < 4.7 || first_only(a))
                || !(a.kind == "play" || a.kind == "ability" && a.click_cost > 0)
                || cost(a) > cash
                || seen.contains(&a.id)
            {
                continue;
            }
            seen.push(a.id);
            spent += a.click_cost.max(1);
            cash -= cost(a);
            if a.kind == "play" {
                played += 1;
                cash += income(a).unwrap_or(0);
            }
            if spent >= self.clicks {
                break;
            }
        }
        if room + played <= 0 {
            return None;
        }
        let mut reserve = fee;
        for server in &self.view.servers {
            if server.id == "archives" && !self.view.corp.discard.iter().any(agenda) {
                continue;
            }
            let cost = server.ice.iter().map(defense::fee).sum::<i64>();
            reserve = reserve.max(cost + if server.id == dest { fee } else { 0 });
        }
        if agendas > 0 && self.hand.len() as i64 - played >= 3 {
            reserve = (reserve + 3).max(14)
        }
        spent += (reserve - cash).max(0);
        let refill = agendas > 0 && self.hand.len() <= 3;
        let fund = self.credits < 4 && income(plan).is_none() && self.hand.len() >= 3;
        if !fund && (refill || spent < self.clicks) {
            return Some(draw);
        }

        // A transaction can leave a previously useful action outclassed
        // by a draw. Reprice the remaining known plays after the payout.
        // An installed income ability doesn't occupy a slot in this pass.
        if agendas != 0
            || self.clicks > 3
            || room < 0
            || !offers.iter().any(|a| a.kind == "credit")
            || !matches!(rules(plan)?.play, [Effect::Gain(_)])
        {
            return None;
        }
        let gain = self.cash_gain(plan);
        if gain <= 0 {
            return None;
        }
        let next = Seat {
            clicks: self.clicks - 1,
            credits: self.credits + gain,
            new_server: Server::default(),
            ..*self
        };
        let priority = next.draw_priority(self.hand.len() as i64 - 1);
        let better = offers
            .iter()
            .filter(|a| {
                a.kind == "play"
                    && a.card != plan.card
                    && !first_only(a)
                    && cost(a) <= next.credits
                    && a.click_cost <= next.clicks
            })
            .any(|a| next.development_rank(a) >= priority);
        (priority > next.credit_priority() && !better).then_some(draw)
    }

    fn agenda_install(&self, action: &Offer, face: &Card, site: &Server) -> i64 {
        let points = i64::from(face.points.unwrap_or(0));
        let needed = i64::from(face.advancement.unwrap_or(5));
        if needed < self.clicks && needed + cost(action) <= self.credits {
            return if near_win(&self.view.corp, points) {
                290
            } else {
                168 + points
            };
        }
        self.stage_agenda(action.id, face, site)
    }

    fn stage_agenda(&self, id: Option<PrintId>, face: &Card, site: &Server) -> i64 {
        self.stage_behind(id, face, site, defense::Layer::Current)
    }

    fn stage_behind(
        &self,
        id: Option<PrintId>,
        face: &Card,
        site: &Server,
        change: defense::Layer<'_>,
    ) -> i64 {
        let points = i64::from(face.points.unwrap_or(0));
        let needed = i64::from(face.advancement.unwrap_or(5));
        if site.ice.is_empty() && !matches!(change, defense::Layer::Outside(_)) {
            return 0;
        }
        // Keep only one exposed scoring attempt. An immediate score
        // has already been considered before reaching this staging pass.
        if self.view.servers.iter().any(|s| s.root.iter().any(agenda)) {
            return 0;
        }
        let acceleration = self.delayed_advances();
        let now = (needed - 3 - acceleration).max(0);
        if self.clicks <= now || self.level == ARCHITECT && self.credits == 0 && now > 0 {
            return 0;
        }
        // A fresh agenda can earn its first-advance payout this turn or
        // next, never both. The first credit must already be available.
        let refund = self.bank().refund;
        let funds = (self.credits - now + if now > 0 { refund } else { 0 }).max(0);
        let guard = self.coverage_with(site, funds, change);
        let hard = self.level == ARCHITECT;
        if hard
            && self.opponent.is_some()
            && self.view.phase == "action"
            && let Some(id) = id
            && self.exposes_score(id, site, guard)
        {
            return 0;
        }
        let tax = if hard && guard.stop { 9. } else { guard.tax };
        if tax < 1.3 {
            return 0;
        }
        let minimum = if hard {
            13.min(self.view.runner.credits + 4) as f64
        } else if self.level == APPRENTICE {
            1.3
        } else {
            5.
        };
        let narrow = !guard.stop && tax < minimum && self.view.corp.deck >= 6;
        if narrow && !self.relieves_hq(id, tax, funds, now) {
            return 0;
        }
        let later = needed - now;
        let next_actions = ((later + 1) / 2).max(later - acceleration);
        // A spare click on either side of the intervening Runner turn
        // can fund the first advance. Rezzing ice must be funded earlier.
        let spare = (self.clicks - 1 - now) + (3 - next_actions);
        let bank = funds - guard.paid + spare;
        let deferred = if now == 0 && bank > 0 { refund } else { 0 };
        let short = hard && bank + deferred < next_actions;
        if short {
            if narrow {
                return 0;
            }
            // When HQ is about to concede the game, forcing another run
            // can be preferable even if a complete score needs more cash.
            if self.opponent.is_none() {
                return 0;
            }
            if self.view.corp.deck >= 6 && self.hand.iter().filter(agenda).count() < 3 {
                let (hit, win) = self.hq_risk(None, self.installed_accesses("hq") as usize);
                if win == 0. && hit < 0.5
                    || self
                        .coverage_after(self.server("hq"), self.credits, None)
                        .stop
                {
                    return 0;
                }
            }
        }
        // A payout only influences staging on Hard, where it replaces
        // the points bonus while short of funds. Otherwise ties respect
        // hand order, irrespective of the agenda's scoring payout.
        let reward = if !hard {
            0
        } else {
            let income = self.credits < 10
                && id.is_some_and(|id| {
                    trace7_rules::cards::effects(id, trace7_rules::cards::Event::Scored)
                        .any(|e| matches!(e, Effect::Gain(1..)))
                });
            let points_bonus = if income { 10 } else { (points * 9 + 1) / 2 };
            if near_win(&self.view.corp, points) {
                points_bonus + 14
            } else {
                points_bonus
            }
        };
        let base = if hard {
            100
        } else if self.level == APPRENTICE {
            57
        } else {
            77
        };
        base + (tax.min(12.) * 1.3).round() as i64 + reward - if short { 32 } else { 0 }
    }

    pub(super) fn corp_play(&self, action: &Offer, face: &Card, d: &Definition) -> i64 {
        let name = action.server.as_deref().unwrap_or_default();
        let target = self.server(name);
        let root = &target.root;
        let runner = &self.view.runner;
        let grip = runner.hand_size as i64;
        match face.kind {
            Kind::Operation => {
                let hit = self.strike(action, d, runner.tags);
                if hit.damage > grip {
                    return 345;
                }
                if let Some(amount) = d.play.iter().find_map(|e| match e {
                    Effect::AdvancePrevious(n) => Some(i64::from(*n)),
                    _ => None,
                }) {
                    // A placement still saves a click and a credit when it
                    // cannot complete the score in the current action phase.
                    return if self
                        .view
                        .servers
                        .iter()
                        .flat_map(|s| &s.root)
                        .any(|p| agenda(p) && !p.installed_this_turn && left(p) >= amount)
                    {
                        220
                    } else {
                        0
                    };
                }
                if d.play.contains(&Effect::TrashProgramOrHardware) {
                    return if self.view.rig.is_empty() { 0 } else { 100 };
                }
                if hit.damage > 0 && (hit.damage >= 3 || grip - hit.damage < 2) {
                    return 143;
                }
                if let Some(avoid) = tag_offer(d) {
                    return self.tag_offer_priority(action, avoid);
                }
                if action.click_cost > 1 && matches!(d.play, [Effect::Tag(_)]) {
                    return self.tag_setup_priority();
                }
                if hit.tags > 0 && (self.clicks > 1 || hit.tags > 1) {
                    return 111;
                }
                if hit.damage > 0 {
                    return 83;
                }
                if d.trace.is_some() && self.credits - cost(action) > runner.credits {
                    return 99;
                }
                if income(d) && self.credits < 5 { 93 } else { 0 }
            }
            Kind::Agenda
                if root.iter().all(|q| {
                    printed(q).is_some_and(|c| c.kind == Kind::Upgrade || c.has_subtype("ambush"))
                }) =>
            {
                self.agenda_install(action, face, target)
            }
            Kind::Ice => (10. * self.ice_install(action, face, target)).round() as i64,
            Kind::Asset if root.is_empty() && income(d) => {
                if !target.ice.is_empty()
                    || self
                        .view
                        .servers
                        .iter()
                        .flat_map(|s| &s.root)
                        .any(|p| p.id == action.id)
                {
                    return 0;
                }
                if campaign(action) {
                    71
                } else if self.credits <= 8 {
                    67
                } else {
                    43
                }
            }
            Kind::Asset
                if root
                    .iter()
                    .all(|p| printed(p).is_some_and(|c| c.kind == Kind::Upgrade)) =>
            {
                self.install_decoy(action, target)
            }
            Kind::Upgrade => {
                if root.iter().any(|p| p.id == action.id)
                    || face.unique
                        && self
                            .view
                            .servers
                            .iter()
                            .flat_map(|s| &s.root)
                            .any(|p| p.id == action.id)
                {
                    return 0;
                }
                match face.id.as_str() {
                    "flagship" | "the_red_room" => {
                        if name == "rd" {
                            78
                        } else {
                            50
                        }
                    }
                    _ if !remote(target) || target.ice.is_empty() => 0,
                    "manegarm_skunkworks" => 67,
                    "anoetic_void" => 81,
                    _ => 35,
                }
            }
            _ => 0,
        }
    }

    pub(super) fn rez(&self, action: &Offer) -> i64 {
        let Some(face) = printed(action) else {
            return 0;
        };
        let Some(uid) = action.card.as_deref() else {
            return 0;
        };
        let run = self.view.run.as_ref();
        let server = run.map_or("", |r| r.server.as_str());
        let site = self.server(server);
        match face.kind {
            Kind::Ice
                if run
                    .and_then(|r| r.ice.as_ref())
                    .is_some_and(|p| p.uid == uid) =>
            {
                if !self.view.heist && !self.view.mission {
                    // With no opposing list to price a winning central breach,
                    // preserve the full defense of a staged agenda. This includes
                    // a stack of affordable ice that a single rez could strand.
                    if self.opponent.is_none()
                        && cost(action) > 0
                        && self.view.offers.iter().any(|a| a.kind == "continue")
                        && let Some(room) =
                            self.view.servers.iter().find(|s| s.root.iter().any(agenda))
                        && room.id != server
                        && self.credits - cost(action) < self.guard(room, i64::from(i16::MAX)).paid
                    {
                        return 0;
                    }
                    if self.defer_ice(site, uid, cost(action)) {
                        return 0;
                    }
                }
                let threat = site.root.iter().any(agenda) || near_win(&self.view.runner, 2);
                if self.level == ARCHITECT
                    && !threat
                    && server == "archives"
                    && !self.view.corp.discard.iter().any(agenda)
                    && cost(action) >= self.credits
                {
                    0
                } else {
                    160
                }
            }
            Kind::Ice => 0,
            Kind::Asset if rules(action).is_some_and(income) => {
                // A campaign pays on the Corp's start. Do not expose it
                // or drain rez reserves during the Runner's approach.
                if campaign(action) {
                    return if self.view.active.is_corp() && self.view.phase == "start-window" {
                        90
                    } else {
                        0
                    };
                }
                if (self.view.phase != "action" || self.clicks == 0)
                    && rules(action).is_some_and(|d| {
                        d.ai.iter().any(|h| matches!(h, Hint::EconomyAction { .. }))
                    })
                {
                    return 0;
                }
                if run.is_some() && self.credits - cost(action) < 3 && self.level > APPRENTICE {
                    0
                } else {
                    90
                }
            }
            Kind::Upgrade if action.id.and_then(crate::tolls::approach_toll).is_some() => {
                // This is a toll on the attacked server, including an
                // otherwise empty remote. Wait for the final approach.
                if run.is_some_and(|r| r.phase == "approach-server")
                    && site.root.iter().any(|q| q.uid == uid)
                {
                    120
                } else {
                    0
                }
            }
            Kind::Upgrade
                if site.root.iter().any(|q| q.uid == uid)
                    && (site.root.iter().any(agenda) || matches!(server, "rd" | "hq")) =>
            {
                94
            }
            _ => 0,
        }
    }
}
