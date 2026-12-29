//! Value the same install when offered as a basic action or an end-of-turn
//! opportunity. Never count a power payout or a discount from a spent source.
use super::*;
use trace7_rules::{
    Event,
    cards::{
        behavior::{Count, Damage},
        bonuses::Facts,
        effects,
    },
};

// Reading R&D spends the installed copy. A second reading of the same
// card can wait for a draw, shuffle or steal to change the top.
fn reads_rd(a: &trace7_rules::cards::Ability) -> bool {
    matches!(a.cost, Cost::TrashAndPay(0))
        && a.extra.is_none()
        && matches!(
            a.effects(),
            [Effect::LookTop {
                pile: trace7_rules::Side::Corp,
                count: 1,
                ..
            }]
        )
}

fn trash_income(id: PrintId) -> i64 {
    effects(id, Event::PaidTrash)
        .map(|e| {
            if let Effect::Gain(n) = e {
                i64::from(n)
            } else {
                0
            }
        })
        .sum()
}

impl Seat<'_> {
    fn inspection_rebate(&self) -> (i64, bool) {
        let runner = &self.view.runner;
        let mut cash = 0;
        let mut draw = false;
        for id in self
            .rig()
            .filter(|p| !p.suppressed)
            .filter_map(|p| p.id)
            .chain(runner.active_identity)
        {
            cash += trash_income(id);
            draw |= effects(id, Event::PaidTrash).any(|e| matches!(e, Effect::Draw(1..)));
        }
        (
            cash,
            draw && runner.deck > 0 && runner.draw_limit != Some(0),
        )
    }

    /// Could the inspection inform a run this turn? Price the known layers
    /// and leave the decision to attack (including steal costs) to the
    /// ordinary menu after the private look arrives.
    fn can_use_look(&self, clicks: i64, cash: i64) -> bool {
        if clicks <= 0 || self.memory.knowledge.top().is_some() || self.view.corp.deck <= 0 {
            return false;
        }
        let Some(due) = self.inspected_approach() else {
            return false;
        };
        clicks >= due.clicks
            && cash + self.view.corp.bad_pub + clicks - due.clicks >= due.credits
            && self.hand.len() as i64 >= due.cards
    }

    fn inspected_approach(&self) -> Option<planning::Spend> {
        let rd = self.server("rd");
        let (credits, extra) = runs::entry_fees(self.view, rd, true, true);
        let mut due = planning::Spend {
            clicks: 1 + extra,
            credits,
            cards: 0,
        };
        self.price_layers(rd, None, true, &mut due)?;
        Some(due)
    }

    pub(super) fn inspection_payment(&self) -> Option<(usize, i64, bool)> {
        self.opponent?;
        let i = self.view.offers.iter().position(|o| {
            o.kind == "ability"
                && !o.secondary
                && !o.play_warning
                && o.click_cost == 0
                && cost(o) == 0
                && o.direct_ability().is_some_and(reads_rd)
        })?;
        let (cash, draw) = self.inspection_rebate();
        Some((i, cash, draw))
    }

    pub(super) fn inspect_before_run(&self) -> Option<usize> {
        let (i, cash, draw) = self.inspection_payment()?;
        if let Some(id) = self.memory.knowledge.top() {
            // A separate paid window has no run offer yet. The rebate
            // can still be the missing payment on a known top agenda.
            let (fee, clicks, cards) = self.future_steal(self.server("rd"), id)?;
            let due = self.inspected_approach()?;
            let bank = self.credits + self.view.corp.bad_pub - due.credits;
            let grip = self.hand.len() as i64 - due.cards;
            return (self.clicks >= due.clicks + clicks
                && (bank < fee || grip < cards)
                && bank + cash >= fee
                && grip + i64::from(draw) >= cards)
                .then_some(i);
        }
        (self.can_use_look(self.clicks, self.credits + cash) || cash + i64::from(draw) >= 2)
            .then_some(i)
    }

    fn inspection_setup(&self, a: &Offer, id: PrintId, d: &Definition) -> Option<i64> {
        if d.abilities.iter().any(reads_rd) {
            if self.installed(id.name()) {
                return Some(0);
            }
            let (cash, draw) = self.inspection_rebate();
            let useful =
                self.can_use_look(self.clicks - a.click_cost, self.credits - cost(a) + cash);
            let rank = match (useful, cash + i64::from(draw)) {
                (_, 2..) => 98,
                (true, 1) => 86,
                (true, _) => 62,
                _ => 38,
            };
            return Some(self.priced(rank, cost(a)));
        }
        let gain = trash_income(id);
        if gain <= 0 {
            return None;
        }
        // Count each possible payment once. A discarded tool, or one that
        // trashes itself as an effect, doesn't promise another rebate.
        let fuel = |p: PrintId| {
            definition(p).is_some_and(|d| {
                d.abilities
                    .iter()
                    .any(|a| matches!(a.cost, Cost::TrashAndPay(_) | Cost::ClickAndTrash(_)))
            })
        };
        let ready = self
            .rig()
            .chain(self.hand)
            .filter_map(|p| p.id)
            .filter(|&p| fuel(p))
            .count() as i64;
        let future = self.remaining_stack().map_or(0, |list| {
            list.iter()
                .filter(|(id, _)| fuel(**id))
                .map(|(_, n)| i64::from(*n))
                .sum::<i64>()
        });
        let outlay = cost(a) + a.click_cost.max(1);
        let value = if gain * ready > outlay {
            101
        } else if gain * (ready + future / 2) > outlay {
            90
        } else {
            0
        };
        Some(self.priced(value, cost(a)))
    }
}

/// Clickless withdrawals still available on this particular installed copy.
#[derive(Clone, Copy)]
pub(crate) struct PowerIncome {
    pub cost: i64,
    pub gain: i64,
    pub uses: i64,
}

impl Seat<'_> {
    /// Only a dedicated, actually offered payout can be repeated here.
    /// Power on a breaker or shared with another mode is not cash.
    pub(crate) fn power_income_terms(&self, a: &Offer) -> Option<PowerIncome> {
        if self.level != ARCHITECT
            || self.opponent.is_none()
            || a.kind != "ability"
            || action_clicks(a) != 0
            || cost(a) != 0
            || a.early_answer
            || a.play_warning
            || a.secondary
        {
            return None;
        }
        a.direct_ability()?;
        let (n, gain) = dedicated_power(rules(a)?)?;
        let source = self
            .rig()
            .find(|p| !p.suppressed && Some(&p.uid) == a.card.as_ref())?;
        let uses = source.counters.power / n;
        (uses > 0).then_some(PowerIncome {
            cost: n,
            gain,
            uses,
        })
    }
}

/// Carry this payout's physical source through preparation and the
/// live projection. Taking *all* hosted credits can leave a source
/// that accrues a new balance on the very next successful attack.
pub(super) fn limited_payout(offer: &Offer) -> bool {
    offer.kind == "ability"
        && offer.direct_ability().is_some_and(|a| {
            matches!(
                a.payout,
                Some(Payout::FromCounters(_) | Payout::TakeAllPlus(_))
            ) || a.payout.is_some() && matches!(a.cost, Cost::ClickAndTrash(_))
                || crate::income::virus_sale_rate(a).is_some()
        })
}

/// An exclusive balance may fund a future action. A power counter
/// shared with another mode or a breaker is not unrestricted cash.
pub(crate) fn dedicated_power(d: &Definition) -> Option<(i64, i64)> {
    let [ability] = d.abilities else { return None };
    let (cost, gain) = repeated_power(ability)?;
    (d.breaker.is_none()
        && matches!(ability.payout, Some(Payout::Fixed(amount)) if i64::from(amount) == gain)
        && d.triggers.iter().all(|t| t.on == Event::Installed))
    .then_some((cost, gain))
}

/// Counter price and payout of a single legal activation.
pub(super) fn power_payout(a: &trace7_rules::cards::Ability) -> Option<(i64, i64)> {
    match (a.cost, a.effects()) {
        (Cost::Power(n @ 1..), [Effect::Gain(value @ 1..)]) => {
            Some((i64::from(n), i64::from(*value)))
        }
        _ => None,
    }
}

pub(super) fn repeated_power(a: &trace7_rules::cards::Ability) -> Option<(i64, i64)> {
    use trace7_rules::cards::ability::Requirement;
    if a.once || a.extra.is_some() || !matches!(a.requirement, None | Some(Requirement::OwnTurn)) {
        return None;
    }
    power_payout(a)
}

pub(super) fn power_income(d: &Definition) -> Option<i64> {
    let initial = i64::from(d.install_power()?);
    let (price, gain) = d.abilities.iter().find_map(repeated_power)?;
    Some((initial / price) * gain)
}

/// Some hosts automatically pay part of a staged installation each turn.
pub(super) fn stages_install(id: PrintId) -> bool {
    use trace7_rules::cards::selection::{RunnerPile, StorageStep};
    definition(id).is_some_and(|d| d.storage.is_some())
        && effects(id, Event::TurnStarted).any(|e| {
            matches!(
                e,
                Effect::RunnerPile(RunnerPile::Storage(StorageStep::SpendPower))
                    | Effect::Runner(RunnerEffect::OfferHeldInstall(1..))
            )
        })
}

impl Seat<'_> {
    pub(crate) fn install_core(&self, id: PrintId) -> i64 {
        effects(id, Event::Installed)
            .map(|e| match e {
                Effect::Damage(Damage::Core, n) => i64::from(n),
                _ => 0,
            })
            .sum::<i64>()
    }

    pub(super) fn discard_kinds(&self) -> Option<[Kind; 2]> {
        definition(self.view.runner.active_identity?)?
            .modifiers
            .iter()
            .find_map(|m| match *m {
                Modifier::InstallDiscarded(kinds) => Some(kinds),
                _ => None,
            })
    }

    /// The ordinary discard batch offers just one installation. Already
    /// selected cards remain in our grip but leave the legal discard menu.
    /// After choosing a purchase, value the other tools as genuine losses.
    pub(super) fn discard_install_bid(&self, a: &Offer) -> Option<i64> {
        if self.view.focus.is_some() || self.hand.len() as i64 <= self.view.runner.limit {
            return None;
        }
        let bid = self.end_turn_install(a)?;
        let committed = self.hand.iter().any(|p| {
            !self.view.offers.iter().any(|o| {
                o.pick_purpose == Some("discard") && !o.unselect && o.card.as_ref() == Some(&p.uid)
            }) && self
                .end_turn_install(&Offer {
                    id: p.id,
                    card: Some(p.uid.clone()),
                    ..Default::default()
                })
                .is_some_and(|prior| prior >= bid)
        });
        (!committed).then_some(bid)
    }

    /// On the final click, a draw at the limit can buy the same
    /// installation while retaining one more card. Use the discard
    /// picker's best eligible purchase and the full pool cost. The
    /// actual discard can improve the choice after seeing the draw.
    pub(super) fn discard_purchase(&self) -> Option<usize> {
        let r = &self.view.runner;
        if self.level != ARCHITECT
            || self.clicks != 1
            || self.hand.len() as i64 != r.limit
            || self.discard_kinds().is_none()
            || self.available_draws(1) == 0
            || self.heap_locked()
            || self.turn_end_hit() > 0
        {
            return None;
        }
        self.view
            .offers
            .iter()
            .enumerate()
            .filter_map(|(i, a)| {
                if a.kind != "play"
                    || a.secondary
                    || a.early_answer
                    || a.play_warning
                    || !self.hand.iter().any(|p| Some(&p.uid) == a.card.as_ref())
                {
                    return None;
                }
                let id = a.id?;
                let d = definition(id)?;
                let rank = self.end_turn_install(a)?;
                (rank > 200
                    && cost(a) == i64::from(id.card().cost?)
                    && !self.needs_release(a, id.card())
                    && !d.has_play_restrictions()
                    && d.pay_extra.is_empty()
                    && self.install_damage(id) == 0
                    && !crate::intent::site_bound(id))
                .then_some((rank, std::cmp::Reverse(i)))
            })
            .max()
            .map(|(_, std::cmp::Reverse(i))| i)
    }

    /// At the grip limit a draw creates an installation opportunity.
    /// This identity still pays the price and needs a legal program slot.
    pub(super) fn draw_to_install(&self) -> Option<i64> {
        let r = &self.view.runner;
        if self.hand.len() as i64 != r.limit
            || r.draw_limit == Some(0)
            || self.discard_kinds().is_none()
        {
            return None;
        }
        if self.credits >= 3
            && self.view.offers.iter().any(|a| {
                a.kind == "play"
                    && !a.secondary
                    && !a.play_warning
                    && self.end_turn_install(a).is_some_and(|score| score >= 190)
            })
        {
            return Some(43);
        }
        if r.tags != 0 || r.deck <= 3 {
            return None;
        }
        if let Some(stack) = self.remaining_stack() {
            let mut usable = 0;
            for (id, n) in stack {
                let target = Offer {
                    id: Some(id),
                    ..Default::default()
                };
                if n > 0
                    && self
                        .end_turn_install(&target)
                        .is_some_and(|score| score >= 190)
                {
                    usable += i64::from(n);
                }
            }
            if 4 * usable < r.deck {
                return None;
            }
        } else if r.memory >= r.max_memory {
            return None;
        }
        Some(41)
    }

    pub(crate) fn end_turn_install(&self, a: &Offer) -> Option<i64> {
        self.opponent?;
        if a.pick_purpose == Some("install")
            && self.view.runner.tags > 0
            && a.id?.card().has_subtype("connection")
            && let Some(discount) = self.first_tag_discount()
        {
            let left = self.hand.len() as i64 - 1;
            // The tag has already landed. A final discounted install
            // can expose a direct hit even with cash for every tag offer.
            let exposed = self.clicks == 0
                && self.hand.iter().any(|p| Some(&p.uid) == a.card.as_ref())
                && self.tag_damage_at(self.view.runner.tags, true) > left
                || self.response_risk(left, self.credits - cost(a), self.steal_threat());
            if exposed {
                return Some(0);
            }
            // Resolve competing lawful targets with the same bids used
            // before taking the tag. A discard is never this trigger.
            let bid = self
                .connection_bid(a.id?, discount, self.credits)
                .unwrap_or(0);
            return Some(124 + bid.clamp(0, 90));
        }
        let kinds = self.discard_kinds()?;
        let id = a.id?;
        let card = id.card();
        let d = rules(a)?;
        if !kinds.contains(&card.kind) || card.has_subtype("trojan") {
            return None;
        }
        let discount = self.worth_discount(card, d);
        if self.installed(&card.id)
            && !discount
            && !self.refresh_income(id, d)
            && !self.stacks_engine(id, d)
        {
            return None;
        }
        if card.has_subtype("console")
            && self
                .rig()
                .filter_map(|p| p.id)
                .any(|p| p.card().has_subtype("console"))
        {
            return None;
        }
        let r = &self.view.runner;
        let price = self
            .install_price(id, InstallFrom::Standard(0), None, None)?
            .0;
        if card.kind == Kind::Program {
            let released = self
                .rig()
                .filter_map(|p| {
                    let key = p.id?;
                    (p.counters.power == 0 && power_income(rules(p)?).is_some())
                        .then(|| i64::from(key.card().memory.unwrap_or(0)))
                })
                .sum::<i64>();
            if r.memory + i64::from(card.memory.unwrap_or(0)) > r.max_memory + released {
                return None;
            }
        }
        if price > r.credits {
            return None;
        }
        // A discard-triggered installation can spend the prevention
        // money we deliberately kept on the final action. Count only
        // the surviving grip and income collectible before turn end.
        if r.successful_run {
            let grip = (self.hand.len() as i64).min(r.limit);
            let fee = price.max(0) - power_income(d).unwrap_or(0);
            if self.spends_response_defense(grip, r.credits, fee, 0) {
                // Stop favoring this discard. If offered the install
                // itself, explicitly rank it below the option to pass.
                return (a.pick_purpose == Some("install")).then_some(0);
            }
        }
        let rank = if discount {
            86
        } else if d.breaker.is_some() {
            60
        } else {
            self.install_investment(a, card, d).unwrap_or(48)
        };
        (rank > 0).then_some(150 + rank)
    }

    fn refresh_income(&self, id: PrintId, d: &Definition) -> bool {
        power_income(d).is_some() && !self.rig().any(|p| p.id == Some(id) && p.counters.power > 0)
    }

    /// Installing a console discards the old one. Equal memory does
    /// not add capacity, and replacing recurring earnings with a fresh
    /// account pays the full installation cost for only the difference.
    pub(super) fn replaces_run_income(&self, id: PrintId) -> bool {
        if self.level != ARCHITECT || !id.card().has_subtype("console") {
            return false;
        }
        let Some(d) = definition(id) else {
            return false;
        };
        let income = |t| {
            effects(t, Event::SuccessfulRun)
                .any(|e| matches!(e, Effect::Gain(1..) | Effect::Load(1..)))
        };
        if !income(id) && runs::run_event_refund(id) == 0 {
            return false;
        }
        let memory = |definition: &Definition| {
            definition
                .modifiers
                .iter()
                .filter_map(|m| match m {
                    Modifier::Memory(n) => Some(i64::from(*n)),
                    _ => None,
                })
                .sum::<i64>()
        };
        self.rig().filter(|p| !p.suppressed).any(|p| {
            let Some(old) = p.id else { return false };
            if !old.card().has_subtype("console")
                || definition(old).is_none_or(|prior| memory(prior) < memory(d))
            {
                return false;
            }
            income(old)
                || runs::run_event_refund(old) > 0
                    && (self
                        .hand
                        .iter()
                        .filter_map(printed)
                        .any(|f| f.has_subtype("run"))
                        || self.remaining_stack().is_some_and(|list| {
                            list.iter()
                                .any(|(id, n)| *n > 0 && id.card().has_subtype("run"))
                        }))
        })
    }

    pub(super) fn install_investment(&self, a: &Offer, card: &Card, d: &Definition) -> Option<i64> {
        let id = a.id?;
        if cost(a) > 0 && self.replaces_run_income(id) {
            return Some(0);
        }
        let grip = self.hand.len() as i64;
        let r = &self.view.runner;
        let core = self.install_core(id);
        if core > 0 && grip <= core {
            return Some(-200);
        }
        if core > 0
            && d.modifiers
                .iter()
                .any(|m| matches!(m,Modifier::MaxHand(n) if i64::from(*n)>=core))
            && !self.installed(&card.id)
        {
            return Some(94);
        }
        self.opponent?;
        if self.level == ARCHITECT
            && let Some(value) = self.inspection_setup(a, id, d)
        {
            return Some(value);
        }
        if d.ai
            .iter()
            .any(|h| matches!(h, Hint::DrawBy(Count::RunnerClicks)))
        {
            let draws = r.deck.min(self.clicks - a.click_cost);
            return Some(
                if draws < 2 || (grip > r.limit && self.discard_kinds().is_none()) {
                    0
                } else if draws >= 3 {
                    95
                } else {
                    66
                },
            );
        }
        if let Some(amount) = power_income(d)
            && amount > i64::from(card.cost.unwrap_or(0))
        {
            return Some(
                if r.memory + i64::from(card.memory.unwrap_or(0)) > r.max_memory
                    || !self.refresh_income(id, d)
                {
                    0
                } else if r.credits < 8 {
                    75
                } else {
                    55
                },
            );
        }
        let change = d.bonuses.changes?(Facts {
            grip: grip as i16,
            power: 0,
            credits: r.credits as i16,
        });
        if change.clicks <= 0 || core == 0 {
            return None;
        }
        let limit = r.limit - core + i64::from(change.hand);
        let unsafe_install = limit < 3
            || r.tags > 0
            || grip < core + 2
            || r.deck < 4
            || self.lethal_tag_follow_up(limit, i64::MAX, 1)
            || self.response_risk(limit, 0, i64::MAX);
        Some(if unsafe_install {
            -120
        } else {
            72 + 20 * i64::from(change.clicks)
        })
    }
}

impl Seat<'_> {
    fn storage_income(&self, id: PrintId) -> bool {
        let Some(d) = definition(id) else {
            return false;
        };
        self.refresh_income(id, d)
            && self
                .install_price(id, InstallFrom::Standard(0), None, None)
                .is_some_and(|(due, _)| due <= self.credits)
    }

    pub(super) fn can_stage(&self, source: PrintId, child: PrintId) -> bool {
        let c = child.card();
        source != child
            && c.cost.unwrap_or_default() >= 2
            && !self.installed(child.name())
            && (!c.has_subtype("console")
                || !self
                    .rig()
                    .filter_map(printed)
                    .any(|p| p.has_subtype("console")))
            && definition(source)
                .and_then(|d| d.storage)
                .is_some_and(|h| h.permits_print(source, child))
    }

    pub(super) fn storage_priority(&self, a: &Offer, d: &Definition) -> Option<i64> {
        self.opponent?;
        use trace7_rules::cards::selection::{RunnerPile, StorageStep};
        if let Some(id) = a.id.filter(|id| stages_install(*id))
            && a.direct_ability().is_some_and(|b| {
                matches!(
                    b.effects(),
                    [Effect::RunnerPile(RunnerPile::Storage(StorageStep::Host))]
                )
            })
        {
            let host = self.rig().find(|p| a.card.as_ref() == Some(&p.uid))?;
            let useful = host.stored_count == 0
                && host.hosted.is_empty()
                && self.view.runner.tags == 0
                && self
                    .hand
                    .iter()
                    .filter_map(|p| p.id)
                    .any(|child| self.can_stage(id, child));
            return Some(if useful { 75 } else { 0 });
        }
        d.storage?.install?;
        let host = self.rig().find(|p| a.card.as_ref() == Some(&p.uid))?;
        if a.ability_mode == Some("install") {
            return Some(
                if host.stored.iter().any(|&(id, _)| self.storage_income(id)) {
                    97
                } else {
                    0
                },
            );
        }
        if a.ability_mode != Some("host")
            || self.view.runner.tags > 0
            || self.credits > 5
            || self.hand.len() < 4
            || host.stored.len() >= 2
        {
            return None;
        }
        let candidates = self
            .hand
            .iter()
            .filter_map(|p| p.id)
            .filter(|&id| {
                id.card().kind == Kind::Program && !host.stored.iter().any(|(held, _)| *held == id)
            })
            .filter(|&id| {
                self.storage_income(id) || definition(id).is_some_and(|d| d.breaker.is_some())
            })
            .collect::<std::collections::BTreeSet<_>>();
        let exposed = self.exposed_to_response()
            && self.response_risk(
                self.hand.len() as i64 - 2,
                self.credits,
                self.steal_threat(),
            );
        Some(
            if !exposed
                && candidates.len() >= 2
                && candidates.iter().any(|&id| self.storage_income(id))
            {
                81
            } else {
                0
            },
        )
    }

    /// Grade the sale of one physical program, including the lost
    /// coverage and remaining payouts. A spent battery is a good donor.
    pub(crate) fn program_sale(&self, p: &Seen) -> Option<i64> {
        if printed(p)?.kind != Kind::Program {
            return None;
        }
        let d = rules(p)?;
        if power_income(d).is_some() {
            return Some(if p.counters.power == 0 { 105 } else { -1 });
        }
        if let Some(b) = d.breaker {
            let spare = self.rig().any(|q| {
                q.uid != p.uid
                    && !q.suppressed
                    && rules(q)
                        .and_then(|d| d.breaker)
                        .is_some_and(|alt| alt.class == b.class)
            });
            return Some(if spare { 55 } else { -1 });
        }
        Some(45)
    }

    pub(crate) fn store_choice(&self, a: &Offer) -> Option<i64> {
        if let Some(amount) = a.amount
            && let Some(via) = self.view.run.as_ref().and_then(|r| r.source)
            && let Some(depth) = self.matching_depth(via, Some(amount))
        {
            return Some(100 + 3 * depth);
        }
        self.opponent?;
        let id = a.id?;
        let d = definition(id)?;
        if self.view.focus.as_ref().and_then(rules).is_some_and(|d| {
            d.pay_extra
                .iter()
                .any(|fx| matches!(fx, Effect::TrashAsCost(Kind::Program)))
        }) && let Some(program) = self.rig().find(|p| Some(&p.uid) == a.card.as_ref())
        {
            return self.program_sale(program).map(|sale| 100 + sale);
        }
        if a.pick_purpose == Some("trash")
            && power_income(d).is_some()
            && self
                .rig()
                .any(|p| p.counters.power == 0 && Some(&p.uid) == a.card.as_ref())
        {
            return Some(174);
        }
        let storage = self
            .view
            .focus
            .as_ref()
            .and_then(rules)
            .and_then(|def| def.storage);
        if a.pick_purpose == Some("host") {
            if storage.is_some_and(|s| s.install.is_some()) {
                return Some(if self.hand.len() <= 2 {
                    0
                } else if self.storage_income(id) {
                    136
                } else if d.breaker.is_some() {
                    121
                } else {
                    0
                });
            }
            if self.hand.iter().any(|p| a.card.as_ref() == Some(&p.uid))
                && self
                    .hand
                    .iter()
                    .filter_map(rules)
                    .any(|d| self.central_payoff(d))
            {
                return Some(if self.central_payoff(d) { -1 } else { 105 });
            }
        }
        if a.pick_purpose == Some("install")
            && storage?.install.is_some()
            && self.storage_income(id)
        {
            return Some(175);
        }
        None
    }
}
