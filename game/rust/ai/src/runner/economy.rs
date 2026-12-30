//! Short funding searches. Compare banking with the actual probability
//! of drawing each usable event. Unknown extra cards can absorb damage
//! but cannot contribute income to a continuation.
mod acquisition;
use super::*;
use trace7_rules::cards::economy::Economy;

pub(super) const BASIC_CREDIT: i64 = 35;
pub(super) const SURPLUS_CREDIT: i64 = 8;

fn extra_cards(d: &Definition, clicks: i64, first: bool) -> i64 {
    d.modifiers
        .iter()
        .map(|m| match *m {
            Modifier::FirstDraw(n) if first => i64::from(n),
            Modifier::BasicDraw(n) => clicks * i64::from(n),
            _ => 0,
        })
        .sum()
}

#[derive(Clone, Copy, Debug)]
pub(super) struct Income {
    pub cost: i64,
    pub credits: i64,
    pub draw: i64,
    pub clicks: i64,
}

impl Income {
    pub(super) fn from_print(print: PrintId, offer: Option<&Offer>) -> Option<Self> {
        Self::quote(print, offer, None)
    }

    fn quote(print: PrintId, offer: Option<&Offer>, seat: Option<&Seat<'_>>) -> Option<Self> {
        let def = definition(print)?;
        if print.card().kind != Kind::Event
            || def.has_play_restrictions()
            || !def.pay_extra.is_empty()
            || print.card().has_subtype("run")
            || print.card().has_subtype("terminal")
        {
            return None;
        }
        let mut terms = def.play_economy();
        if let Some(s) = seat {
            terms = s.runner_income(Some(print), terms);
        }
        if !terms.direct() {
            return None;
        }
        let (credits, draw) = (terms.credits, terms.draw);
        let cost = offer.map_or_else(|| i64::from(print.card().cost.unwrap_or(0)), cost);
        let clicks = offer.map_or_else(
            || i64::from(trace7_rules::printed_play_clicks(print)),
            |a| a.click_cost.max(1),
        );
        (credits > cost || draw > 0).then_some(Self {
            cost,
            credits,
            draw,
            clicks,
        })
    }

    pub(super) fn from_offer(s: &Seat<'_>, action: &Offer) -> Option<Self> {
        if action.kind != OfferKind::Play
            || action.secondary
            || action.play_warning
            || action.early_answer
        {
            return None;
        }
        Self::quote(action.id?, Some(action), Some(s))
    }
}

#[derive(Clone, Copy)]
struct Budget {
    clicks: i64,
    credits: i64,
    grip: i64,
}

// Credit and event branches stop at four decisions. Keep a bit per distinct
// physical copy, so a payout never funds a second play of the same card.
fn bank(b: Budget, limit: i64, events: &[Income], mut left: u64, nodes: &mut u8) -> i64 {
    let mut value = (b.credits + b.clicks) * 10 + 4 * b.grip.min(limit);
    if b.clicks == 0 || *nodes == 0 {
        return value;
    }
    *nodes -= 1;
    let available = left;
    while left != 0 {
        let i = left.trailing_zeros() as usize;
        left &= left - 1;
        let e = events[i];
        // Bank only as many clicks as necessary to enable this first play.
        let save = (e.cost - b.credits).max(0);
        if save + e.clicks > b.clicks {
            continue;
        }
        let after = Budget {
            clicks: b.clicks - save - e.clicks,
            credits: b.credits + save + e.credits - e.cost,
            grip: b.grip - 1 + e.draw,
        };
        value = value.max(bank(after, limit, events, available ^ (1u64 << i), nodes));
    }
    value
}

fn value(b: Budget, limit: i64, events: &[Income]) -> i64 {
    bank(b, limit, events, (1u64 << events.len()) - 1, &mut 64)
}

impl Seat<'_> {
    /// A plain cash bid can spend a scored card only when the payment
    /// preserves the Runner's score. Other extra costs need their own plan.
    pub(super) fn ordinary_income_cost(&self, ability: &trace7_rules::cards::Ability) -> bool {
        use trace7_rules::{Side, cards::Forfeit};
        match ability.extra.map(|cost| cost.effects) {
            None => true,
            Some([Effect::Forfeit(Forfeit::Cost(Side::Runner))]) => self
                .view
                .runner
                .forfeitable_agendas()
                .any(|card| card.score_points.is_some_and(|points| points <= 0)),
            _ => false,
        }
    }

    /// Price exactly one branch, after the event's card and fee leave
    /// the hand and pool. Revisit the same trade at the live question.
    pub(crate) fn choose_refill(&self, credits: i16, cards: u8, fee: Option<i64>) -> Economy {
        let r = &self.view.runner;
        let grip = r.hand_size as i64 - i64::from(fee.is_some());
        let pool = self.credits - fee.unwrap_or(0);
        let draw = i64::from(cards)
            .min(r.deck)
            .min(r.draw_limit.map_or(i64::MAX, |n| n as i64));
        let risk = self.score_exposure().max(self.tag_damage(r.tags));
        if draw > 0 && (grip < risk || pool >= 5 && grip + draw <= r.limit || credits <= 0) {
            Economy {
                draw,
                ..Default::default()
            }
        } else {
            Economy {
                credits: credits.into(),
                ..Default::default()
            }
        }
    }

    /// Live event quote only. A later draw in a chain would see a
    /// different grip and cannot spend this same quote again.
    pub(crate) fn conditional_refill(&self, d: &Definition, a: &Offer) -> Option<Economy> {
        let draw = d.play_income().find_map(|i| match i {
            trace7_rules::cards::economy::Income::Draw(rule) => Some(rule),
            _ => None,
        })?;
        let r = &self.view.runner;
        let from_grip = self.hand.iter().any(|p| Some(&p.uid) == a.card.as_ref());
        let grip = r.hand_size.saturating_sub(usize::from(from_grip));
        let (cards, bonus) = draw.quote(grip, r.limit.max(0) as usize, |rule| {
            rule.count(
                a.id,
                std::iter::empty(),
                self.view
                    .rig
                    .iter()
                    .filter(|p| {
                        p.orientation != Some(trace7_rules::observation::Orientation::Facedown)
                    })
                    .filter_map(|p| p.id),
            )
        });
        Some(Economy {
            draw: (cards as i64)
                .min(r.deck)
                .min(r.draw_limit.map_or(i64::MAX, |n| n as i64)),
            credits: match bonus {
                Some(Effect::GainPerTag) => r.effective_tags(),
                _ => 0,
            },
            ..Default::default()
        })
    }

    /// Count the same visible cards as resolution. Future copies entering
    /// the heap and later installs can increase the payout after replanning.
    pub(crate) fn runner_income(&self, source: Option<PrintId>, mut terms: Economy) -> Economy {
        use trace7_rules::cards::economy::CreditRule;
        if let Some(CreditRule::PerRunnerCard { cards, .. }) = terms.variable {
            terms.credits += cards.count(
                source,
                self.view.runner.discard.iter().filter_map(|p| p.id),
                self.view
                    .rig
                    .iter()
                    .filter(|p| {
                        p.orientation != Some(trace7_rules::observation::Orientation::Facedown)
                    })
                    .filter_map(|p| p.id),
            ) as i64;
            terms.variable = None;
        }
        terms
    }

    pub(super) fn basic_cards(&self, clicks: i64) -> i64 {
        if clicks <= 0 {
            return 0;
        }
        self.basic_yield(clicks, false).min(self.view.runner.deck)
    }

    fn basic_yield(&self, clicks: i64, next_turn: bool) -> i64 {
        clicks
            + self
                .rig()
                .filter(|p| !p.suppressed)
                .filter_map(|p| {
                    let first = next_turn || !p.used.first().copied().unwrap_or(false);
                    Some(extra_cards(rules(p)?, clicks, first))
                })
                .sum::<i64>()
    }

    /// Compare one basic draw per future turn with the same rig plus this
    /// upgrade to estimate whether it can repay the installation.
    /// Ignore cards that wouldn't fit even in an empty grip.
    pub(super) fn basic_draw_install(&self, d: &Definition, price: i64) -> Option<i64> {
        let extra = extra_cards(d, 1, true);
        if extra == 0 {
            return None;
        }
        let r = &self.view.runner;
        let width = self.basic_yield(1, true);
        let draws = |n: i64| {
            let useful = n.min(r.limit).max(1);
            (r.deck + useful - 1) / useful
        };
        let saved = draws(width) - draws(width + extra);
        // At break-even, buy earlier options only when there is room
        // for the improved draw after spending the installation card.
        // A single extra card can merely replace this install.
        let room = r.limit - r.hand_size as i64 + 1;
        let early = room > width && self.clicks > 1;
        Some(
            if saved > 1 && (saved > price + 1 || saved == price + 1 && early) {
                // Extra options are most valuable when we can still
                // deploy them. Keep the ordinary development bid when
                // buying the extra draw would consume the reserve.
                let reserve = self.cash_reserve().min(6);
                let bid = if self.credits - price < reserve {
                    54
                } else {
                    85
                };
                self.priced(bid, price)
            } else {
                0
            },
        )
    }

    pub(crate) fn remaining_stack(&self) -> Option<List> {
        let v = self.view;
        let runner = &v.runner;
        let mut remaining = self.own?.clone();
        for &copy in &runner.opening_extras {
            let count = remaining.entry(copy).or_default();
            *count = count.checked_add(1)?;
        }
        let mut outside = |card: &Seen| {
            if let Some(n) = card
                .id
                .and_then(trace7_rules::cards::deck_print)
                .and_then(|id| remaining.get_mut(&id))
            {
                *n = n.saturating_sub(1);
            }
        };
        for p in self
            .hand
            .iter()
            .chain(self.rig())
            .chain(v.rig.iter().filter(|p| {
                p.orientation == Some(trace7_rules::observation::Orientation::Facedown)
            }))
            .chain(&runner.other)
            .chain(&runner.discard)
            .chain(&runner.scored)
        {
            outside(p);
        }
        // An unaccounted facedown card is not a known card in the stack.
        // Skip this search if the observed zones do not partition the list.
        if remaining.values().map(|n| i64::from(*n)).sum::<i64>() != runner.deck {
            return None;
        }
        Some(remaining)
    }

    /// Secure a first source of repeated cash early. Quote a real
    /// purchase or a paid stack search, including the memory released
    /// by the tutor. Never assume the registered copy is still there.
    pub(crate) fn income_purchase(&self) -> Option<(PrintId, i64)> {
        self.income_target().map(|(source, _, fee)| (source, fee))
    }

    pub(super) fn income_target(&self) -> Option<(PrintId, PrintId, i64)> {
        if self.level != ARCHITECT
            || !self.practice
            || near_win(&self.view.corp, 2)
            || self
                .rig()
                .any(|p| p.id.is_some_and(development::repeatable))
        {
            return None;
        }
        let income = |id: PrintId| id.card().kind == Kind::Program && development::repeatable(id);
        if let Some(id) = self
            .hand
            .iter()
            .filter_map(|p| p.id)
            .find(|&id| income(id) && self.grip_install(id).space() >= 0)
        {
            return Some((
                id,
                id,
                self.install_price(id, InstallFrom::Standard(0), None, None)?
                    .0,
            ));
        }
        let tutor = |p: &Seen| {
            let id = p.id?;
            let fee = definition(id)?.program_search_fee()?;
            Some((id, i64::from(fee)))
        };
        let (source, fee, room, used) = self
            .rig()
            .filter(|p| !p.suppressed)
            .filter_map(|p| tutor(p).map(|(id, fee)| (id, fee, Some(p), None)))
            .chain(
                self.hand
                    .iter()
                    .filter_map(tutor)
                    .filter(|(id, _)| self.grip_install(*id).space() >= 0)
                    .filter_map(|(id, fee)| {
                        let (price, used) =
                            self.install_price(id, InstallFrom::Standard(0), None, None)?;
                        Some((id, price + fee, None, Some(used)))
                    }),
            )
            .next()?;
        self.remaining_stack()?
            .into_iter()
            .filter(|&(id, n)| {
                n > 0
                    && income(id)
                    && (if used.is_some() {
                        self.grip_install(id)
                    } else {
                        self.new_install(id)
                    })
                    .retiring(room)
                    .space()
                        >= 0
            })
            .filter_map(|(id, _)| {
                let (price, _) =
                    self.install_price(id, InstallFrom::Standard(0), room, used.as_ref())?;
                Some((source, id, fee + price))
            })
            .min_by_key(|&(_, _, fee)| fee)
    }

    fn remaining_income(&self) -> Option<Vec<(u16, Income)>> {
        let mut outs: Vec<_> = self
            .remaining_stack()?
            .into_iter()
            .filter_map(|(id, count)| {
                if count == 0 {
                    return None;
                }
                let event = Income::from_print(id, None)?;
                (event.credits - event.cost > event.clicks).then_some((count, id, event))
            })
            .collect();
        outs.sort_unstable_by_key(|(count, id, _)| (std::cmp::Reverse(*count), id.name()));
        Some(
            outs.into_iter()
                .take(6)
                .map(|(count, _, income)| (count, income))
                .collect(),
        )
    }

    /// Count damage from the installed copies the Runner has actually
    /// seen. A replacement in the same server has a different handle.
    pub(super) fn start_hits(
        &self,
    ) -> impl Iterator<Item = (trace7_rules::cards::behavior::Damage, u16)> {
        self.view
            .servers
            .iter()
            .flat_map(|s| s.root.iter().map(move |p| (p, s.ice.is_empty())))
            .filter(|(p, _)| !p.suppressed)
            .filter_map(|(p, open)| {
                let id = p.id.or_else(|| self.memory.knowledge.known_root(&p.uid))?;
                definition(id)?.root_start_hit(p.counters.advancement, open)
            })
    }

    pub(crate) fn start_damage(&self) -> i64 {
        self.start_hits().map(|(_, n)| i64::from(n)).sum()
    }

    /// Pool money saved by one other legal event. Compare the same
    /// purchase with and without spending the companion now. Don't
    /// add competing uses of one balance, assume a new draw, or carry
    /// credits that would force an end-of-turn upkeep choice.
    pub(super) fn competing_event(
        &self,
        mut spent_card: Option<PrintId>,
        setup: preparation::Step<'_>,
        clicks: i64,
        spent: i64,
    ) -> i64 {
        use trace7_rules::cards::{CompanionSpend, Event, effects};
        let spent = (spent - self.event_accounts(true, false)).max(0);
        if spent == 0 {
            return 0;
        }
        let mut balance = 0;
        let mut refresh = 0;
        let mut upkeep = false;
        for p in self.rig().filter(|p| !p.suppressed) {
            let Some(id) = p.id else { continue };
            let limit = rules(p).and_then(|d| {
                d.modifiers.iter().find_map(|m| match *m {
                    Modifier::CompanionCredits {
                        spend: CompanionSpend::Event,
                        upkeep,
                    } => Some(i64::from(upkeep)),
                    _ => None,
                })
            });
            let Some(limit) = limit else { continue };
            balance += p.counters.credit;
            upkeep |= limit > 0 && p.counters.credit >= limit;
            refresh += effects(id, Event::TurnStarted)
                .filter_map(|e| match e {
                    Effect::Load(n) => Some(i64::from(n)),
                    _ => None,
                })
                .sum::<i64>();
        }
        let mut value = 0;
        for p in self.hand.iter().filter(|p| !setup.consumes(p)) {
            let Some(id) = p.id.filter(|p| p.card().kind == Kind::Event) else {
                continue;
            };
            if Some(id) == spent_card {
                spent_card = None;
                continue;
            }
            let Some(a) = self.view.offers.iter().find(|a| {
                a.kind == OfferKind::Play
                    && !a.secondary
                    && !a.play_warning
                    && a.card.as_ref() == Some(&p.uid)
            }) else {
                continue;
            };
            if cost(a) == 0
                || a.run_targets.is_empty()
                    && Income::from_print(id, Some(a))
                        .is_none_or(|income| income.credits <= income.cost)
            {
                continue;
            }
            let ready = if action_clicks(a) <= clicks && !id.card().has_subtype("priority") {
                balance
            } else if !upkeep {
                balance + refresh + self.event_accounts(id.card().has_subtype("run"), true)
            } else {
                continue;
            };
            value = value.max(cost(a).min(ready) - cost(a).min(ready - spent));
        }
        value
    }

    /// Net proceeds from a single card and click, whether paid by the
    /// play itself or by cashing out its own new counters.
    pub(crate) fn cash_bid(profit: i64) -> i64 {
        (70 + 4 * profit).min(99)
    }

    pub(crate) fn basic_priority(&self, draw: bool) -> i64 {
        if !draw && self.paywall() && self.credits < 5 {
            return 73;
        }
        let grip = self.hand.len() as i64;
        let runner = &self.view.runner;
        let safe = runner.limit.max(0);
        if self.exposed_to_response() {
            if let Some(score) = self.defense_click(draw) {
                return score;
            }
            let threat = self.view.corp.points.max(runner.points);
            if self.response_risk(grip, self.credits, threat) {
                if draw && grip + runner.deck >= 4 && safe >= 4 && self.clicks <= 4 - grip {
                    return 80;
                }
                if !draw && self.clicks == 1 && !self.response_risk(grip, self.credits + 1, threat)
                {
                    return 81;
                }
            }
        }
        if let Some(score) = self.response_reserve(draw) {
            return score;
        }
        if !draw
            && self
                .income_purchase()
                .is_some_and(|(_, fee)| self.credits < fee)
        {
            return 80;
        }
        let defended = self.view.servers.iter().any(|s| !s.ice.is_empty());
        if draw {
            if runner.deck == 0 {
                return 0;
            }
            if self.level == ARCHITECT && grip < safe {
                let danger = self.start_damage();
                if danger == grip + self.clicks && danger <= safe && danger <= grip + runner.deck {
                    return 160;
                }
            }
            if self.level != APPRENTICE
                && self.opponent.is_none()
                && grip < safe.min(3)
                && self
                    .view
                    .corp
                    .identity
                    .is_some_and(|id| id.card().faction == "jinteki")
            {
                return if grip < 2 { 101 } else { 66 };
            }
            if self.level == ARCHITECT && self.opponent.is_some() {
                if grip < safe && self.draw_for_response(grip) {
                    return 85;
                }
                if let Some(value) = self.draw_for_pressure() {
                    return value;
                }
                if let Some(value) = self.draw_to_install() {
                    return value;
                }
                if grip < safe && runner.basic_draw_rewards[0] > 0 {
                    return 74;
                }
                if runner.tags > 0 && self.credits < runner.basic_remove_tag_cost() {
                    return 0;
                }
            }
            let exposed = self.level == ARCHITECT
                && grip <= safe
                && self.view.servers.iter().any(|site| {
                    !matches!(site.id.as_str(), "rd" | "hq" | "archives")
                        && site
                            .root
                            .iter()
                            .any(|p| self.unknown_prize(p) && grip < 2 + p.counters.advancement)
                });
            if grip < 2 || exposed || runner.tags > 0 && grip < 4 {
                return 67;
            }
            if grip >= safe {
                return if self.credits >= self.money_goal() {
                    15
                } else {
                    0
                };
            }
            if self.opponent.is_some() && defended && self.credits < 7 && grip >= 3 {
                return 26;
            }
            return if self.level == ARCHITECT { 42 } else { 32 };
        }
        let basic = if self.credits < 2 {
            50
        } else if self.credits >= self.money_goal() {
            SURPLUS_CREDIT
        } else if self.credits < 5 || self.level == ARCHITECT {
            BASIC_CREDIT
        } else {
            24
        };
        basic.max(self.credit_for_play()).max(self.fund_attack())
    }

    pub(super) fn economy_search(&self) -> Option<usize> {
        let v = self.view;
        let r = &v.runner;
        let grip = self.hand.len() as i64;
        if self.opponent.is_none()
            || !(2..=4).contains(&self.clicks)
            || self.credits > 4
            || r.tags > 0
            || grip >= r.limit
            || r.deck <= r.limit
            || r.limit <= 0
        {
            return None;
        }
        let draw = v
            .offers
            .iter()
            .position(|o| o.kind == OfferKind::Draw && !o.early_answer)?;
        let credit = v
            .offers
            .iter()
            .position(|o| o.kind == OfferKind::Credit && !o.early_answer)?;
        // Prefer a real available payout or a productive install/run.
        let basic = self.basic_priority(false).max(self.basic_priority(true));
        if v.offers.iter().any(|o| match o.kind {
            OfferKind::Ability | OfferKind::Play | OfferKind::Run => self.rank(o) >= basic,
            _ => false,
        }) {
            return None;
        }
        let count = self.basic_cards(1);
        if count > r.deck - r.limit {
            return None;
        }
        let mut held: Vec<_> = self
            .hand
            .iter()
            .filter_map(|p| {
                let offer = v
                    .offers
                    .iter()
                    .find(|o| o.kind == OfferKind::Play && o.card.as_deref() == Some(&p.uid));
                if offer.is_some_and(|o| o.secondary || o.play_warning) {
                    return None;
                }
                let event = Income::quote(p.id?, offer, Some(self))?;
                (event.credits - event.cost > event.clicks).then_some(event)
            })
            .take(62)
            .collect();
        let b = Budget {
            credits: self.credits,
            clicks: self.clicks,
            grip,
        };
        let known = value(b, r.limit, &held);
        let after = Budget {
            clicks: b.clicks - 1,
            grip: b.grip + count,
            ..b
        };
        let miss = value(after, r.limit, &held);
        let mut better = 0;
        for (copies, event) in self.remaining_income()? {
            held.push(event);
            let hit = value(after, r.limit, &held);
            held.pop();
            better += i64::from(copies) * (hit - miss).max(0);
        }
        // TS asks for an expected improvement over banking of more
        // than 0.15 credits. Keep both the score and probabilities exact.
        if better > 0 && 2 * better > (2 * (known - miss) + 3) * r.deck {
            Some(draw)
        } else if self.hand.len() >= 3 && self.basic_priority(false) > self.basic_priority(true) {
            Some(credit)
        } else {
            None
        }
    }
}

/// Counters that can be turned directly into credits without a click.
fn virus_payment(ability: &trace7_rules::cards::Ability) -> Option<(i64, i64)> {
    match (ability.cost, ability.effects()) {
        (Cost::Virus(count @ 1..), [Effect::Gain(gain @ 1..)]) => {
            Some((count.into(), i64::from(*gain)))
        }
        _ => None,
    }
}

/// Cash this installation can pay out from its own fresh counters.
/// A second physical copy supplies a second balance, even under the
/// same title. Shared counters cannot make either purchase profitable.
pub(super) fn loaded_payout(id: PrintId, bonus: impl Fn() -> i64) -> Option<i64> {
    use trace7_rules::cards::{Event, effects};
    let d = definition(id)?;
    let payout = |a: &trace7_rules::cards::Ability| {
        if a.once || a.requirement.is_some() || a.extra.is_some() {
            return None;
        }
        let (cost, gain) = virus_payment(a)?;
        let count: i64 = effects(id, Event::Installed)
            .map(|e| match e {
                Effect::AddVirus(n) => i64::from(n),
                _ => 0,
            })
            .sum();
        let count = count + bonus();
        (count >= cost).then_some(count / cost * gain)
    };
    d.abilities.iter().filter_map(payout).max()
}

pub(super) fn loaded_income(id: PrintId) -> bool {
    loaded_payout(id, || 0).is_some()
}

impl Seat<'_> {
    /// A paid ability can cash out its own counters before passing priority.
    /// Legality alone is insufficient: a depleted program can still spend
    /// shared viruses that other programs need for access or breaking.
    pub(crate) fn local_virus_income(&self, offer: &Offer) -> bool {
        let Some((count, _)) = offer.direct_ability().and_then(virus_payment) else {
            return false;
        };
        self.rig().any(|p| {
            Some(&p.uid) == offer.card.as_ref() && !p.suppressed && p.counters.virus >= count
        })
    }

    /// A quoted click ability that earns cash and cards with no resource or
    /// discard cost. Such a draw can replace either basic click.
    pub(super) fn paid_draw(&self, offer: &Offer) -> Option<Income> {
        if offer.kind != OfferKind::Ability
            || offer.early_answer
            || offer.secondary
            || offer.play_warning
        {
            return None;
        }
        let source = self
            .rig()
            .find(|p| Some(&p.uid) == offer.card.as_ref() && !p.suppressed)?;
        let ability = offer.direct_ability()?;
        let mut income = Self::income_draw(ability, source.counters.power)?;
        income.cost = cost(offer);
        Some(income)
    }

    pub(super) fn income_draw(
        ability: &trace7_rules::cards::ability::Ability,
        power: i64,
    ) -> Option<Income> {
        let Cost::Click(clicks) = ability.cost else {
            return None;
        };
        if ability.requirement.is_some() {
            return None;
        }
        let terms = ability.economy(power.try_into().ok()?);
        let (credits, draw) = (terms.credits, terms.draw);
        (terms.direct() && draw > 0 && credits > 0).then_some(Income {
            cost: 0,
            credits,
            draw,
            clicks: i64::from(clicks),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::position;
    use trace7_rules::{Side::Runner, id};

    #[test]
    fn drawing_to_fund_a_held_payout_requires_enough_live_outs() {
        let mut v = position(Runner, "action");
        v.corp.deck = 10;
        v.runner.limit = 5;
        v.runner.deck = 10;
        v.runner.clicks = 3;
        v.runner.credits = 2;
        v.offers = vec![
            Offer {
                kind: OfferKind::Credit,
                ..Default::default()
            },
            Offer {
                kind: OfferKind::Draw,
                ..Default::default()
            },
        ];
        let mut own = List::default();
        for name in ["sure_gamble", "femme_fatale", "inti"] {
            let print = id(name).unwrap();
            own.insert(print, 1);
            v.hand.push(Seen {
                id: Some(print),
                uid: name.into(),
                ..Default::default()
            });
        }
        let blanks = id("mayfly").unwrap();
        own.insert(blanks, 9);
        own.insert(id("easy_mark").unwrap(), 1);
        let pick = |v: &Observation, own: &List| {
            let list = List::default();
            let ctx = Context {
                level: ARCHITECT,
                practice: true,
                own: Some(own),
                opponent: Some(&list),
                ..Default::default()
            };
            crate::decide(v, &Memory::default(), ctx).unwrap().index
        };
        assert_eq!(pick(&v, &own), 0);
        own.insert(blanks, 8);
        own.insert(id("strike_fund").unwrap(), 1);
        assert_eq!(pick(&v, &own), 1);
        v.runner.credits = 3;
        assert_eq!(pick(&v, &own), 0);
    }
}
