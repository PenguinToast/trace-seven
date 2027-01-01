//! Rank the investment independently of its eventual payout. A credit
//! can be spent on either setup or passage, never both on the same run.
mod strength;
use super::*;
use crate::income::deposit;
pub(super) use strength::run_boost;
use trace7_rules::cards::ai::Setup;

/// A single click can spend installed counters for a larger refill.
pub(super) fn draw_charge(a: &trace7_rules::cards::Ability) -> bool {
    matches!(a.cost, Cost::ClickPower(_)) && matches!(a.effects(), [Effect::Draw(2..)])
}

impl Seat<'_> {
    pub(super) fn protects_cybernetics(&self) -> bool {
        self.rig().any(|p| {
            p.live_text()
                .is_some_and(|d| d.modifiers.contains(&Modifier::ProtectCybernetics))
        })
    }

    /// This persistent prevention changes the purchase price in grip.
    /// Leave expendable shields for the following approach and reply.
    pub(super) fn install_damage(&self, id: PrintId) -> i64 {
        self.install_injury(id).0
    }

    /// Grip loss and the part of that loss that also raises core damage.
    pub(super) fn install_injury(&self, id: PrintId) -> (i64, i16) {
        use trace7_rules::cards::{Event, behavior::Damage, effects};
        effects(id, Event::Installed)
            .filter_map(|e| match e {
                Effect::Damage(kind, n) => Some((kind, n)),
                Effect::CyberneticDamage(kind, n) if !self.protects_cybernetics() => {
                    Some((kind, u16::from(n)))
                }
                _ => None,
            })
            .fold((0, 0), |(loss, core), (kind, n)| {
                (
                    loss + i64::from(n),
                    core + if matches!(kind, Damage::Core) {
                        n as i16
                    } else {
                        0
                    },
                )
            })
    }
}

fn offers_tag(d: &Definition) -> bool {
    d.abilities.iter().any(|a| {
        a.effects()
            .iter()
            .any(|e| matches!(e, Effect::Tag(1..) | Effect::UnpreventableTag(1..)))
    })
}

/// A sale leaves the outlet in play. Payments that also trash it cannot
/// be valued as an ongoing source of income.
pub(super) enum Sale {
    Fixed(i64),
    PrintedAndDraw(&'static trace7_rules::cards::selection::trade::Trade),
}

pub(super) fn sale(d: &Definition) -> Option<Sale> {
    use trace7_rules::cards::selection::trade::{Area, Benefit, Payment};
    let t = d.trade?;
    if !matches!(t.area, Area::OtherInstalled) || !matches!(t.payment, Payment::TrashAsCost) {
        return None;
    }
    match t.benefit {
        Benefit::Steps([Effect::Gain(n @ 1..)]) => Some(Sale::Fixed(i64::from(*n))),
        Benefit::PrintedCost {
            then: [Effect::Draw(1)],
        } if d.triggers.len() == 1
            && d.triggers[0].on == trace7_rules::cards::Event::FirstRunStarted =>
        {
            Some(Sale::PrintedAndDraw(t))
        }
        _ => None,
    }
}

/// Only fixed proceeds can be quoted without a specific installed target.
pub(super) fn sale_yield(d: &Definition) -> Option<i64> {
    match sale(d)? {
        Sale::Fixed(n) => Some(n),
        Sale::PrintedAndDraw(_) => None,
    }
}

pub(super) fn free_recovery(d: &Definition) -> bool {
    use trace7_rules::cards::ability::Requirement;
    d.heap_install.is_some()
        && d.abilities
            .iter()
            .any(|a| a.requirement == Some(Requirement::HeapProgram))
}

impl Seat<'_> {
    /// Value the next copy by the programs it can still make cheaper.
    /// A spent once-per-turn discount is available again next turn.
    pub(super) fn worth_discount(&self, card: &Card, d: &Definition) -> bool {
        if self.opponent.is_none() || self.view.runner.deck < 4 {
            return false;
        }
        let Some(rebate) = d.modifiers.iter().find_map(|m| match *m {
            Modifier::ProgramDiscount(n) | Modifier::FirstProgramDiscount(n) => Some(i64::from(n)),
            _ => None,
        }) else {
            return false;
        };
        let saved = |p: PrintId| {
            if p.card().kind != Kind::Program {
                return 0;
            }
            let price = |discount| {
                self.install_cost(
                    p,
                    InstallFrom::Standard(discount),
                    None,
                    InstallWindow::NextTurn,
                )
            };
            price(0)
                .zip(price(rebate))
                .map_or(0, |(before, after)| before - after)
        };
        let hand = self
            .hand
            .iter()
            .filter_map(|f| f.id)
            .map(saved)
            .sum::<i64>();
        let draws = self
            .remaining_stack()
            .into_iter()
            .flatten()
            .map(|(p, n)| saved(p) * i64::from(n))
            .sum::<i64>();
        hand + draws > i64::from(card.cost.unwrap_or_default())
    }

    pub(super) fn money_goal(&self) -> i64 {
        if self.level == ARCHITECT {
            self.cash_goal()
        } else {
            7
        }
    }

    /// With repeatable income, taper the value of the next cash click
    /// from two basic credits to one as the bank approaches its target.
    pub(super) fn repeatable_income_bid(&self, bank: i64) -> i64 {
        let goal = self.money_goal();
        economy::BASIC_CREDIT * (goal + (2 * (goal - bank)).clamp(0, goal)) / goal
    }

    pub(super) fn breaker_count(&self) -> usize {
        self.rig()
            .filter(|p| p.live_text().is_some_and(|d| d.breaker.is_some()))
            .count()
    }

    /// A tutor is a selection of a printed tool, not a purchase. Reserve
    /// pricing applies later if the search also offers installation.
    pub(crate) fn breaker_pick(&self, a: &Offer) -> Option<i64> {
        let decline = a.kind == OfferKind::Choice && a.mode.as_deref() == Some("decline");
        if self.view.side.is_corp()
            || !(decline || a.card_pick && a.kind == OfferKind::Select)
            || !self
                .view
                .focus
                .as_ref()
                .and_then(rules)?
                .ai
                .iter()
                .any(|h| matches!(h, Hint::Setup(Setup::BreakerSearch)))
        {
            return None;
        }
        if decline {
            // Shuffling without finding a tool is the fallback for this
            // search. No optional installation has been paid for yet.
            return Some(7);
        }
        let breaker = rules(a)?.breaker?;
        let value = self.breaker_install(a, breaker);
        // A backup in the grip makes searching for this same tool less
        // valuable. Easy deliberately ignores that opportunity cost.
        let in_grip = self.level != APPRENTICE && self.hand.iter().any(|p| p.id == a.id);
        Some(if value > 0 {
            140 + value - 100 * i64::from(in_grip)
        } else {
            40 - 100 * i64::from(in_grip)
        })
    }

    /// A search has value only while it can add a useful tool. An
    /// incomplete list cannot prove that the stack has no such target.
    fn searchable_coverage(&self) -> Option<bool> {
        Some(self.remaining_stack()?.into_iter().any(|(id, count)| {
            if count == 0 || self.hand.iter().any(|p| p.id == Some(id)) {
                return false;
            }
            definition(id).and_then(|d| d.breaker).is_some_and(|b| {
                let candidate = Offer {
                    id: Some(id),
                    ..Default::default()
                };
                self.breaker_install(&candidate, b) > 0
            })
        }))
    }

    /// Retain the tool that solves the current or a known upcoming
    /// encounter. Ordinary grip value prices flexibility and duplicate
    /// installations, independently of the immediate play ranking.
    pub(crate) fn discard_from_grip(&self, a: &Offer) -> i64 {
        let (Some(card), Some(d)) = (printed(a), rules(a)) else {
            return 0;
        };
        if self.unneeded_meat_shield(d) || a.id.is_some_and(|id| self.replaces_run_income(id)) {
            // This score ranks what to discard, not what to install.
            return 200;
        }
        if self.level == ARCHITECT && matches!(d.play, [Effect::DrawTogether(3..)]) {
            return 90;
        }
        if let Some(score) = self.keep_sweep(a, d) {
            return score;
        }
        if a.pick_purpose == Some(PickPurpose::Discard)
            && let Some(score) = self.discard_install_bid(a)
        {
            return score;
        }
        // A spare repeatable tool supplies no new coverage. Use the live
        // discard menu: cards already selected may still appear in the grip.
        if self.level > APPRENTICE
            && (card.unique
                || card.has_subtype("console")
                // One copy covers a future root. Further copies have
                // no independent payoff on a board with no targets.
                || self.replaces_with_remote_access(a.id)
                    && self.view.servers.iter().all(|site|site.root.is_empty())
                || d.breaker.is_some_and(|b| {
                    b.payment == BreakPayment::Credits && !b.trash_after_run() && d.bypass.is_none()
                }))
            && self.view.offers.iter().any(|o| {
                o.id == a.id && o.card != a.card && o.pick_purpose == a.pick_purpose && !o.unselect
            })
        {
            // Unlike duplicate equipment, another consumable can
            // serve a future target. Keep it over a live install.
            return if card.kind == Kind::Event { 195 } else { 200 };
        }
        let has_hint = |check: fn(&Hint) -> bool| d.ai.iter().any(check);
        let keep = if self.opponent.is_some() && self.central_payoff(d) {
            100
        } else if self.keep_reset(a) {
            74
        } else if card.kind == Kind::Event && (income(d) || d.pays_after_run()) {
            70
        } else if let Some(value) = a
            .id
            .and_then(|id| self.campaign_income(id, d, i64::from(card.cost.unwrap_or_default())))
        {
            value
        } else if self.level == ARCHITECT && d.program_host.is_some_and(|h| h.search.is_some()) {
            a.id.and_then(|id| {
                let price =
                    self.install_cost(id, InstallFrom::Standard(0), None, InstallWindow::Current)?;
                self.hosted_search(d, Some((id, price)))
            })
            .map_or(0, |q| q.0)
        } else if self.worth_discount(card, d) {
            86
        } else if d.modifiers.contains(&Modifier::HostIce)
            && a.id.is_some_and(|id| {
                (self.view.run.is_none() || self.pays_with_grip(a))
                    && self
                        .install_price(id, InstallFrom::Standard(0), None, None)
                        .and_then(|(fee, _)| self.retained_host(id, self.credits - fee))
                        .is_some()
            })
        {
            // A copy on another ice cannot cover this host. Retain it
            // like a breaker for a known defense until the gap closes.
            100
        } else if self.level == ARCHITECT
            && Self::tagged_mill(d)
            && self.view.runner.tagged()
            && self.mill_installed()
        {
            // A tagged copy can be trashed with a basic Corp click.
            // Keep a replacement without buying two repeatable tools.
            90
        } else if self.installed(&card.id)
            && !a
                .id
                .is_some_and(|id| self.stacks_engine(id, d) || self.refills_breaker(id, d))
        {
            0
        } else if let Some(priority) = a.id.and_then(|id| self.directive_value(id, false)) {
            priority
        } else if let Some(value) = self.tagged_access_setup(d) {
            value
        } else if let Some(value) = self.lock_value(d) {
            value
        } else if let Some(value) = a.id.and_then(|id| self.virus_support(id, d, 0)) {
            value.min(100)
        } else if let Some(value) = a.id.and_then(|id| self.mill_component(id, d)) {
            // A held component can justify a later turn's first install
            // even when deploying it now would expose it without a use.
            value * 2 / 3
        } else if let Some(b) = d.breaker {
            if self
                .view
                .run
                .as_ref()
                .and_then(|r| r.ice.as_ref())
                .is_some_and(|ice| matches_class(ice, b.class))
            {
                150
            } else if self.opponent.is_some()
                && d.bypass.is_none()
                && self.breaker_install(a, b) == 0
            {
                // The tutor and installation quotes found no uncovered
                // visible layer or remaining registered class.
                10
            } else if self.layers().any(|ice| {
                ice.id.is_some() && matches_class(ice, b.class) && self.row_price(ice).is_none()
            }) {
                100
            } else if b.trash_after_run() {
                20
            } else {
                60
            }
        } else if has_hint(|h| matches!(h, Hint::Setup(Setup::BreakerSearch)))
            && let Some(useful) = self.searchable_coverage()
        {
            if useful { 70 } else { 0 }
        } else if has_hint(|h| matches!(h, Hint::Setup(Setup::GrowingAccess))) {
            75
        } else if d.income_abilities().next().is_some()
            || matches!(
                d.alternative_breach,
                Some(trace7_rules::cards::AlternativeBreach::Payout)
            )
            || has_hint(|h| matches!(h, Hint::Setup(Setup::SellCounters) | Hint::RunFunding))
        {
            71
        } else {
            let multi = has_hint(|h| matches!(h, Hint::ExtraAccess))
                || a.id.is_some_and(|id| {
                    central::access_limit(id, true) > 0 || runs::adds_to_multiaccess(id)
                })
                || (d.storage.is_some() && a.id.and_then(cross_access::stored_hq_access).is_some())
                || d.play_runs()
                    .any(|step| matches!(step.run.extra_access, Access::Extra(_)));
            let draws = d.refill().is_some_and(|terms| terms.draw > 0)
                || has_hint(|h| matches!(h, Hint::ExtraDraw | Hint::Setup(Setup::CreditsOrCards)))
                || d.clear_or_draw().is_some_and(|(_, cards)| cards > 0)
                || d.play_runs().any(|step| step.run.draw_on_success > 0);
            let base = if card.has_subtype("console") {
                600
            } else {
                285
            };
            let value = base
                + 135 * i64::from(draws)
                + 260 * i64::from(multi)
                + 85 * i64::from(allocation::weakener(d) || d.bypass.is_some())
                + 130
                    * i64::from(
                        income(d)
                            || has_hint(|h| {
                                matches!(h, Hint::Setup(Setup::LoadIncome | Setup::CreditsOrCards))
                            }),
                    )
                - 14 * i64::from(card.cost.unwrap_or(0));
            let flexible = (value + 5) / 10;
            // Use the same public payoff test as deployment. Retain a
            // feasible reusable engine up to the value of general coverage.
            if self.practice
                && self.level > APPRENTICE
                && let Some(quote) =
                    a.id.and_then(|id| self.install_quote(self.new_install(id), 0, 0))
            {
                flexible.max(quote.value.min(60))
            } else {
                flexible
            }
        };
        200 - keep
    }

    pub(crate) fn event_priority(&self, d: &Definition) -> Option<i64> {
        if self.level == ARCHITECT {
            if let Some(value) = self.sale_income(d) {
                return Some(value);
            }
            if let [Effect::RevealStackSplit { count, trash, per }] = d.play {
                let n = i64::from(*count).min(self.view.runner.deck);
                if n <= 1 || self.hand.len() as i64 >= self.view.runner.limit {
                    return Some(0);
                }
                let stack = self.remaining_stack()?;
                let (mut discarded, mut total) = (0, 0);
                for (id, copies) in stack {
                    total += i64::from(copies);
                    if id.card().kind == *trash {
                        discarded += i64::from(copies)
                    }
                }
                if total == 0 {
                    return None;
                }
                // The event spends one grip card. Do not treat the
                // random discarded tools as free, guaranteed income.
                let kept = n * (total - discarded);
                let rebate = n * discarded * i64::from(*per);
                return Some(if kept >= 2 * total && kept + rebate >= 3 * total {
                    76
                } else {
                    0
                });
            }
        }

        if self.level == ARCHITECT
            && let [Effect::ToGrip(trace7_rules::cards::selection::ToGrip::Top { count, max })] =
                d.play
        {
            let seen = self.view.runner.deck.min(i64::from(*count));
            let added = seen.min(i64::from(*max)) - 1;
            // At capacity a filtered replacement can find missing tools
            // without discarding. Use the same values as the ensuing
            // picker, over the registered cards still in the stack.
            if seen > 1
                && added == 0
                && self.hand.len() as i64 >= self.view.runner.limit - 1
                && let Some(stack) = self.remaining_stack()
            {
                let useful: i64 = stack
                    .into_iter()
                    .filter(|&(id, n)| {
                        n > 0
                            && id.card().kind != Kind::Event
                            && !self.installed(id.name())
                            && !self.hand.iter().any(|p| p.id == Some(id))
                            && self.discard_from_grip(&Offer {
                                id: Some(id),
                                pick_purpose: Some(PickPurpose::Recover),
                                ..Default::default()
                            }) <= 115
                    })
                    .map(|(_, n)| i64::from(n))
                    .sum();
                // At least a third of a high-priority card per sample.
                if 3 * seen * useful >= self.view.runner.deck {
                    return Some(74);
                }
            }
            return Some(
                if added <= 0 || self.hand.len() as i64 >= self.view.runner.limit {
                    0
                } else if seen > added + 1 {
                    83
                } else {
                    46
                },
            );
        }
        if let Some(value) = self.current_value(d) {
            return Some(value);
        }
        if matches!(
            d.play,
            [Effect::ToGrip(
                trace7_rules::cards::selection::ToGrip::Breaker
            )]
        ) {
            if self.view.runner.deck == 0 {
                return Some(0);
            }
            let Some(pool) = self.remaining_stack() else {
                return Some(50);
            };
            let mut value = 0;
            for (id, count) in pool {
                if count == 0
                    || self.installed(id.name())
                    || self.hand.iter().any(|p| p.id == Some(id))
                {
                    continue;
                }
                if let Some(b) = definition(id).and_then(|d| d.breaker) {
                    let target = Offer {
                        id: Some(id),
                        ..Default::default()
                    };
                    value = value.max(self.breaker_install(&target, b));
                }
            }
            return Some(if value >= 70 {
                80
            } else if value > 0 {
                41
            } else {
                0
            });
        }
        let hand = self.hand.len();
        let last = self.clicks == 1;
        d.ai.iter().find_map(|h| match *h {
            Hint::FlexibleIncome => Some(55),
            Hint::Refill => {
                let terms = d.play_economy();
                if terms.cash_only() && terms.credits == 9 {
                    Some(100)
                } else if terms.lose_click && terms.credits > 0 {
                    Some(if last {
                        100
                    } else if self.credits < 3 {
                        68
                    } else {
                        18
                    })
                } else if terms.lose_click && terms.draw > 0 {
                    Some(if last && hand <= 4 {
                        90
                    } else if hand < 2 {
                        62
                    } else {
                        18
                    })
                } else {
                    None
                }
            }
            Hint::Setup(Setup::CreditsOrCards) => Some(if hand <= 4 || self.credits >= 5 {
                65
            } else {
                36
            }),
            Hint::Setup(Setup::BreakerSearch) => Some(
                if !self
                    .searchable_coverage()
                    .unwrap_or_else(|| self.breaker_count() < 3)
                {
                    0
                } else if self.memory.runs.successful() {
                    80
                } else {
                    35
                },
            ),
            _ => None,
        })
    }

    /// Price setup against the same recovery and funding opportunities
    /// as a bid or break. Beyond an ordinary cushion, charge for a
    /// missed play only if the payment actually delays that play.
    pub(super) fn priced(&self, value: i64, price: i64) -> i64 {
        self.price_install(value, price, None)
    }

    fn price_install(&self, value: i64, price: i64, access: Option<PrintId>) -> i64 {
        if self.opponent.is_none() || price <= 0 {
            return value;
        }
        let cushion = self.cash_reserve().min(6);
        let mut reserved = (price - (self.credits - cushion).max(0)).max(0);
        // The reserve funds attacks. Keep the ordinary price and delay
        // when these credits already buy a better funded attack.
        if reserved > 0 && access.is_some_and(|id| self.productive_access(id, price)) {
            reserved = 0;
        }
        let delay =
            self.funded_followup(self.credits, price, self.hand.len() as i64, self.clicks - 1);
        (value - (22 * price + 95 * reserved + 5) / 10 - (10. * delay).round() as i64).max(0)
    }

    /// Link or unused memory can enable a payout. Link can also discount a
    /// trace. Do not buy the conditional payout ahead of its enabler.
    fn support_install(&self, id: PrintId, d: &Definition) -> Option<i64> {
        use crate::income::rig_income;
        use trace7_rules::cards::ice::Subroutine;
        if self.level != ARCHITECT {
            return None;
        }
        let link = self.view.runner.link;
        let free = self.projected_memory().unused();
        if rig_income(id, link, free) > 0 {
            return Some(75);
        }
        let added: i64 = d
            .modifiers
            .iter()
            .filter_map(|m| match m {
                Modifier::Link(n) => Some(i64::from(*n)),
                _ => None,
            })
            .sum();
        let memory = self.grip_install(id).unused() - free;
        // A before-trace gain, unlike extra link, still earns credits
        // even when the base trace was already covered. Install around
        // a public trace, especially a bypass we can initiate each turn.
        let gain = routes::gain_on(Some(id), trace7_rules::Event::BeforeTrace);
        if added <= 0 && memory <= 0 && gain <= 0 {
            return None;
        }
        if self
            .rig()
            .filter(|p| !p.suppressed)
            .chain(self.hand)
            .filter_map(|p| p.id)
            .any(|target| {
                rig_income(target, link + added, free + memory) > rig_income(target, link, free)
            })
        {
            return Some(79);
        }
        if added <= 0 && gain <= 0 {
            return None;
        }
        let helps = |base: i16| gain > 0 || self.trace_floor(i64::from(base)) > 0;
        let repeated = self
            .rig()
            .filter(|p| !p.suppressed)
            .filter_map(|p| rules(p)?.trace)
            .any(|t| matches!(t.failure, [Effect::BypassEncounter]) && helps(t.base));
        if repeated {
            return Some(if gain > 0 { 75 } else { 67 });
        }
        let contested = self
            .view
            .servers
            .iter()
            .flat_map(|s| &s.ice)
            .filter(|p| p.rezzed && !p.suppressed)
            .filter_map(|p| rules(p)?.ice)
            .any(|ice| {
                ice.subs
                    .iter()
                    .any(|row| matches!(row, Subroutine::Trace(t) if helps(t.base)))
            })
            || self
                .memory
                .knowledge
                .known_after_draw()
                .filter_map(|t| definition(t)?.trace)
                .any(|t| helps(t.base));
        contested.then_some(58)
    }

    /// A finite meat shield has no payoff in a match without a
    /// relevant attack. With an unknown registration keep the reserve.
    pub(super) fn unneeded_meat_shield(&self, d: &Definition) -> bool {
        use trace7_rules::cards::{
            Subroutine,
            behavior::Damage,
            combat::{Facts, Impact},
            effects, prevention,
        };
        let (Some(list), Some(prevent)) = (self.opponent, d.prevention) else {
            return false;
        };
        if !d.abilities.is_empty() || !d.modifiers.is_empty() {
            return false;
        }
        let probe = |kind| {
            prevent(prevention::Facts {
                kind,
                first: true,
                remaining: 1,
                power: 1,
                funds: 10,
                copies: 1,
                access: true,
                during_run: true,
            })
        };
        if probe(Damage::Meat).is_none_or(|r| r.cost != prevention::Cost::Power)
            || probe(Damage::Net).is_some()
            || probe(Damage::Core).is_some()
        {
            return false;
        }
        let mut attacks = list.keys().copied().chain(self.view.corp.identity);
        let tagged = Facts {
            tagged: true,
            ..Facts::default()
        };
        !attacks.any(|id| {
            let Some(c) = definition(id) else {
                return false;
            };
            let meat = |e| matches!(c.impact(e, tagged), Some(Impact::Damage(Damage::Meat, _)));
            c.attack_effects().any(meat)
                || c.abilities
                    .iter()
                    .any(|a| a.effects().iter().copied().any(meat))
                || c.triggers.iter().any(|t| effects(id, t.on).any(meat))
                || c.ice.is_some_and(|ice| {
                    ice.subs.iter().any(
                        |row| matches!(row, Subroutine::Damage(hit) if hit.kind == Damage::Meat),
                    )
                })
        })
    }

    pub(super) fn stacks_engine(&self, id: PrintId, d: &Definition) -> bool {
        let face = id.card();
        self.widens_access(face, d)
            || !face.unique
                && d.modifiers.contains(&Modifier::ProtectOtherResources)
                && self.mill_component(id, d).is_some()
            || self.level == ARCHITECT
                && !face.unique
                && (economy::loaded_income(id) || Self::run_bank(d).is_some())
            || !face.unique
                && (self.level == ARCHITECT || d.hosted_credits.is_some())
                && matches!(
                    crate::income::AssetBank::read(id),
                    Some(crate::income::AssetBank::Campaign { .. })
                )
            || !face.unique
                && matches!(
                    d.credit_scope,
                    trace7_rules::cards::bonuses::CreditScope::Event
                        | trace7_rules::cards::bonuses::CreditScope::RunEvent
                )
            || !face.unique && !face.has_subtype("console") && self.support_install(id, d).is_some()
    }

    /// Ordinary setup value before any concrete run is available.
    /// Printed cost measures long-term value. The actual offer and any
    /// companion money determine how much of the reserve we spend now.
    fn delayed_setup(&self, face: &Card, price: i64, value: i64) -> i64 {
        let reserve = self.level == ARCHITECT && self.credits - price < 3;
        let value = value - 14 * i64::from(face.cost.unwrap_or(0));
        self.priced((value + 5) / 10 - 14 * i64::from(reserve), price)
    }

    /// Value finite draws and trash synergies before the generic estimate
    /// for a rig ability. Use the same price when deciding what to keep.
    fn support_value(&self, d: &Definition, price: i64) -> Option<i64> {
        if let Some(value) = self.lock_value(d) {
            return Some(self.priced(value, price));
        }
        if d.abilities.iter().any(draw_charge) {
            return Some(if self.view.runner.deck >= 2 { 71 } else { 0 });
        }
        let earns_removal = d.ai.iter().any(|h| matches!(h, Hint::ClearTagAtStart))
            && d.ai.iter().any(|h| matches!(h, Hint::TrashPayoff));
        let enables_removal =
            d.ai.iter().any(|h| matches!(h, Hint::RemoveToWeaken(1..))) || disrupt::removes_ice(d);
        if (earns_removal || enables_removal) && self.trash_payoff() {
            return Some(self.priced(64, price));
        }
        None
    }

    /// Use the same effects as breach sizing and live run selection.
    /// These are setup values. Actual redirects and paid accesses still
    /// require the account and activation checks on the later run.
    fn route_support(&self, id: PrintId, d: &Definition, price: i64) -> Option<i64> {
        use trace7_rules::cards::{Event, Redirect, bonuses::Spend, effects};
        if self.opponent.is_none() || self.view.heist.is_some() {
            return None;
        }
        let charged =
            central::access_limit(id, true) > 0 && d.install_power().is_some_and(|n| n > 0);
        if charged || runs::adds_to_multiaccess(id) {
            return Some(if self.view.corp.deck <= 1 {
                0
            } else {
                self.delayed_setup(id.card(), price, 285 + 260)
            });
        }
        let redirect = matches!(
            d.run_notes.redirect,
            Some(Redirect::Optional { stealth: 1.., .. })
        );
        let paid = d
            .modifiers
            .iter()
            .any(|m| matches!(m, Modifier::PayForCentralAccess { .. }));
        let grade = if redirect || paid {
            let source = |p: PrintId| p.card().has_subtype("stealth");
            let supplied = self.rig().chain(self.hand).filter_map(|p| p.id).any(source)
                || self
                    .own
                    .is_some_and(|list| list.iter().any(|(&p, &n)| n > 0 && source(p)));
            if !supplied {
                return Some(0);
            }
            if redirect {
                return Some(self.priced(80, price));
            }
            76
        } else if d
            .modifiers
            .iter()
            .any(|m| matches!(m, Modifier::ReplaceRevealTrash(_)))
            && self.view.corp.deck > 0
        {
            75
        } else if d.hosted_credits.is_some_and(|spend| spend(Spend::OwnRun))
            && effects(id, Event::RunEventPlayed).any(|e| matches!(e, Effect::Load(1..)))
        {
            66
        } else if d.modifiers.contains(&Modifier::RecycleTrashed) && self.trash_payoff() {
            64
        } else {
            return None;
        };
        let short = self.credits - price < 3;
        Some(self.priced(grade - 14 * i64::from(short), price))
    }

    pub(super) fn hq_drain(id: PrintId) -> i64 {
        use trace7_rules::{
            Side,
            cards::{Event, effects},
        };
        effects(id, Event::SuccessfulHq)
            .filter_map(|e| match e {
                Effect::GainFor(Side::Corp, n) if n < 0 => Some(-i64::from(n)),
                _ => None,
            })
            .sum()
    }

    /// Tagged central access is live now or enabled by a voluntary
    /// tag source. Do not plan around voluntarily keeping a tag the
    /// Corp can punish. The ordinary clear policy still protects assets.
    fn tagged_access_setup(&self, d: &Definition) -> Option<i64> {
        d.tagged_central_access()?;
        let r = &self.view.runner;
        if self.level != ARCHITECT
            || (!r.always_tagged && (self.opponent.is_none() || self.tag_has_reply(r.tags.max(1))))
            || self.view.corp.deck <= 1 && self.view.corp.hand_size <= 1
        {
            return None;
        }
        if r.tagged() {
            return Some(79);
        }
        self.rig()
            .filter(|p| !p.suppressed)
            .chain(self.hand.iter())
            .filter_map(rules)
            .any(offers_tag)
            .then_some(63)
    }

    /// Install tools that widen or redirect a breach, or pay on successful
    /// runs. Look at the same effects the route planner prices after install.
    /// A plain run ability duplicates an action already on the menu.
    pub(super) fn engine_install(&self, id: PrintId, d: &Definition, price: i64) -> i64 {
        use trace7_rules::cards::{
            AlternativeBreach, Event,
            bonuses::{Balance, Spend},
            effects,
        };
        let on_install = self.install_damage(id) as usize;
        if on_install > 0 && on_install >= self.hand.len() {
            return 0;
        }
        if self.level == ARCHITECT
            && let Some(value) = self.turn_attack(id, Some(price))
        {
            return value;
        }
        if let Some(base) = self.tagged_access_setup(d) {
            return self.price_install(base, price, Some(id));
        }
        if let Some(base) = self.directive_value(id, false) {
            return self.priced(base, price);
        }
        if Self::extra_break_fee(id).is_some()
            && self.extra_break_price().is_none()
            && self.rig().filter(|p| !p.suppressed).any(|p| {
                ready_click_break(p, true).is_some()
                    || rules(p).and_then(|d| d.breaker).is_some_and(|b| {
                        matches!(b.payment, BreakPayment::Power(_)) && p.counters.power > 0
                    })
            })
        {
            return self.priced(82, price);
        }
        if let Some(base) = self.sacrifice_install(d) {
            return self.priced(base, price);
        }
        if self.opponent.is_some() && investment::stages_install(id) {
            let short = self.level == ARCHITECT && self.credits - price < 3;
            return self.priced(if short { 51 } else { 65 }, price);
        }
        if self.level == ARCHITECT && d.abilities.iter().any(draw_priority::filters_draw) {
            return if self.view.runner.deck >= 4 && !self.installed(id.name()) {
                self.priced(68, price)
            } else {
                0
            };
        }
        if self.level == ARCHITECT {
            use trace7_rules::cards::economy::{Income, start::Payout};
            // Estimate the current bracket without banking on the Corp
            // keeping this balance through its next turn.
            for income in d.income_on(Event::TurnStarted) {
                if let Income::TurnStart(Payout::Runner(reward)) = income {
                    let base = match reward(self.view.corp.credits as i16) {
                        Some(Effect::GainClicks(1..)) => 86,
                        Some(Effect::Draw(1..)) if self.view.runner.deck > 0 => 77,
                        Some(Effect::Gain(1..)) => 74,
                        _ => return 0,
                    };
                    return self.priced(base, price);
                }
            }
            if Self::hq_drain(id) > 0
                && self
                    .return_crossing(self.server("hq"))
                    .is_some_and(|visit| {
                        visit.credits <= self.view.corp.bad_pub + 1
                            && visit.clicks == 1
                            && visit.cards == 0
                    })
            {
                return self.priced(70, price);
            }
            // One saved click per useful extra card, or per credit
            // earned alongside a draw. Require enough stack to repay
            // the install instead of buying an engine at exhaustion.
            let bonus = d
                .bonuses
                .changes
                .map(|changes| {
                    changes(trace7_rules::cards::bonuses::Facts {
                        grip: self.hand.len().saturating_sub(1) as i16,
                        power: d.install_power().unwrap_or(0),
                        credits: (self.credits - price).max(0) as i16,
                    })
                    .basic_draw_reward
                })
                .unwrap_or(0);
            if let Some(value) = self.basic_draw_install(d, price) {
                return value;
            }
            if bonus > 0 {
                return if self.view.runner.deck > price + 1 {
                    self.priced(76, price)
                } else {
                    0
                };
            }
        }
        if self.level == ARCHITECT
            && matches!(d.alternative_breach, Some(AlternativeBreach::Payout))
        {
            return self.payout_install(id, price);
        }
        if deposit(d).is_some() {
            return 71;
        }
        if let Some(value) = self.virus_support(id, d, price) {
            return value;
        }
        if let Some(value) = self.mill_install(id, d) {
            return value;
        }
        if self.level == ARCHITECT
            && d.modifiers
                .iter()
                .any(|m| matches!(m, Modifier::RefundLostClicks(1..)))
        {
            let loses = |p: &Seen| {
                p.id.is_some_and(|t| {
                    effects(t, Event::TurnStarted).any(|e| matches!(e, Effect::LoseClick))
                })
            };
            if self.rig().any(|p| !p.suppressed && loses(p)) {
                return self.priced(84, price);
            }
            if self.hand.iter().any(loses) {
                return self.priced(64, price);
            }
        }
        if self.level == ARCHITECT
            && let Some(value) = self.strength_install(id, d, price)
        {
            return value;
        }
        if let Some(value) = self.support_install(id, d) {
            return self.priced(value, price);
        }
        let taxed = d
            .modifiers
            .iter()
            .any(|m| matches!(m, Modifier::IceRezTax(1..)));
        let drawn = effects(id, Event::IceRezzed)
            .find_map(|effect| match effect {
                Effect::Draw(n) => Some(i64::from(n)),
                _ => None,
            })
            .unwrap_or_default()
            .min(self.view.runner.deck);
        if (taxed || drawn > 0) && self.layers().any(|ice| !ice.rezzed) {
            return if taxed { 65 } else { 40 + 10 * drawn };
        }
        if self.level == ARCHITECT
            && d.designated_run(trace7_rules::cards::selection::Site::Hq)
                .is_some()
        {
            let best = ["hq", "rd", "archives"]
                .into_iter()
                .filter_map(|lane| self.delayed_route(id, lane))
                .max()
                .unwrap_or_default();
            // The Corp has time to protect the target. Discount the
            // current quote even when the current route is wide open.
            return self.priced((best * 2 / 3).clamp(0, 74), price);
        }
        if central::pays_designated(id) {
            // Funds for the next contest can come straight back on
            // success. Reserve only the unrecovered part when an open
            // central and a follow-up click make that possible.
            let recovered = if self.clicks > 1 {
                self.open_designated_income(id, 1)
            } else {
                0
            };
            return self.priced(99, (price - recovered).max(0));
        }
        if let Some((value, _)) = self.break_mark(id) {
            return self.priced(value, price);
        }
        if let Some(value) = self
            .support_value(d, price)
            .or_else(|| self.route_support(id, d, price))
        {
            return value;
        }
        // The ability may name only the approach. Look up where the
        // installed card would actually breach, just as for a live run.
        if d.modifiers
            .iter()
            .any(|m| matches!(m, Modifier::BreachInstead { .. }))
            && let Some(route) = self.alternate(id)
            && self.view.corp.deck > 0
            && route.breach.id() == "rd"
        {
            let immediate = self.clicks > route.clicks
                && self.server(route.entry.id()).ice.is_empty()
                && !self.server(route.breach.id()).ice.is_empty();
            let synergy = offers_tag(d)
                && (self
                    .identities()
                    .any(|p| effects(p.print, Event::TaggedFromZero).next().is_some())
                    || self.own.is_some_and(|list| {
                        list.iter().any(|(&p, &n)| {
                            n > 0
                                && definition(p)
                                    .is_some_and(|tool| tool.tagged_central_access().is_some())
                        })
                    }));
            if immediate || synergy {
                return self.priced(72, price);
            }
        }
        if routes::gain_on(Some(id), Event::PowerAdded) > price
            && effects(id, Event::EquipmentInstalled)
                .any(|e| matches!(e, Effect::Runner(RunnerEffect::Power(1..))))
        {
            return 71;
        }
        if self.level == ARCHITECT
            && d.modifiers
                .iter()
                .any(|m| matches!(m, Modifier::CompanionCredits { .. }))
        {
            return 67;
        }
        let (draw, cash) = routes::first_success_reward(id, &self.view.runner);
        let draws = self.view.runner.deck > 0 && draw > 0;
        if self.level == ARCHITECT && draws {
            return if cash > 0 { 99 } else { 85 };
        }
        if self.level == ARCHITECT
            && d.modifiers.contains(&Modifier::AccessTrashWithVirus)
            && effects(id, Event::Installed).any(|e| matches!(e, Effect::AddVirus(1..)))
        {
            return self.access_tool_install(id, price);
        }
        if self.level == ARCHITECT
            && self.opponent.is_some()
            && on_install == 0
            && accounts::trash_endowment(id, d) > price
            && let bid = self.access_tool_install(id, price)
            && bid > 0
        {
            return bid;
        }
        if Self::trash_tool_draw(d) > 0 {
            let stock = if self.view.runner.deck > 0 {
                self.priced(if self.opponent.is_some() { 64 } else { 76 }, price)
            } else {
                0
            };
            if self.level == ARCHITECT && self.opponent.is_some() {
                return stock.max(self.access_tool_install(id, price));
            }
            if stock > 0 {
                return stock;
            }
        }
        if self.opponent.is_some() && self.view.heist.is_none() {
            if central::charges_rd_on_hq(id) {
                // Installing, earning a counter and spending it require
                // three separate actions. A possible answer to each ice
                // doesn't mean both runs are affordable this turn.
                if self.view.corp.deck <= 1 {
                    return 0;
                }
                if self.clicks < 3
                    || ["hq", "rd"]
                        .iter()
                        .any(|name| !self.server(name).ice.is_empty())
                {
                    return self.delayed_setup(id.card(), price, 285 + 260);
                }
            }
            if d.modifiers.contains(&Modifier::HostIce)
                && routes::gain_on(Some(id), Event::SuccessfulRun) > 0
            {
                return self.delayed_setup(id.card(), price, 285 + 130);
            }
        }
        if central::charges_rd_on_hq(id)
            && self.view.corp.deck > 1
            && ["hq", "rd"].into_iter().all(|name| {
                self.server(name)
                    .ice
                    .iter()
                    .all(|p| !p.rezzed || self.row_price(p).is_some())
            })
            || routes::rd_trash_width(d).is_some()
            || routes::gain_on(Some(id), Event::SuccessfulRun) > 0
            || draws
            || cash > 0
            || [Event::HqAccessCount, Event::RdAccessCount]
                .into_iter()
                .any(|when| central::grows_access(id, when))
            || d.run_abilities().any(|(_, step)| {
                step.run.success_server.is_some() || step.run.extra_access != Access::None
            })
        {
            return self.price_install(99, price, Some(id));
        }
        // A breach replacement beats a credit click only if there is
        // a profitable assignment that preserves the valuable accesses.
        let assignment = matches!(d.alternative_breach, Some(AlternativeBreach::GainFirstChosen(gain))
            if gain >= 2 && self.profitable_assignment(i64::from(gain)));
        let filter = d.modifiers.contains(&Modifier::FilterFirstDraw) && self.view.runner.deck >= 2;
        let mut draws = 0;
        let mut lost = 0;
        for effect in effects(id, Event::TurnStarted) {
            match effect {
                Effect::Draw(n) => draws += i64::from(n),
                Effect::LoseClick => lost += 1,
                _ => (),
            }
        }
        let draws_pay = draws > lost && self.view.runner.deck >= 2 * draws;
        if self.level == ARCHITECT
            && let Some(r) = d.bonuses.recurring.filter(|r| {
                matches!(r.amount, Balance::Fixed(1..))
                    && ((r.accepts)(Spend::PlayEvent) || (r.accepts)(Spend::PlayRunEvent))
            })
        {
            let common = self.event_accounts(false, true);
            let running = self.event_accounts(true, true);
            let payable = |t: PrintId| {
                let card = t.card();
                let run = card.has_subtype("run");
                let supplied = if run { running } else { common };
                card.kind == Kind::Event
                    && (run || (r.accepts)(Spend::PlayEvent))
                    && i64::from(card.cost.unwrap_or_default()) > supplied
            };
            let held = self
                .hand
                .iter()
                .filter(|p| p.id.is_some_and(payable))
                .count() as i64;
            // Count one saving per event, even when its price is higher.
            // Avoid financing a rebate with money needed to play the events.
            if held > 0 && self.credits - price >= 3 {
                let future = self.remaining_stack().map_or(0, |stack| {
                    stack
                        .into_iter()
                        .filter(|(t, _)| payable(*t))
                        .map(|(_, n)| i64::from(n))
                        .sum::<i64>()
                });
                let expected = future * 9.min(self.view.runner.deck) / self.view.runner.deck.max(1);
                if held + expected >= price + 2 {
                    return self.priced(84, price);
                }
            }
        }
        // Restricted credits must apply to a run or an actual purchase.
        // Do not count the balance toward the price of this installation.
        let recurring = d.bonuses.recurring.is_some_and(|r| {
            matches!(r.amount, Balance::Fixed(1..))
                && ([(true, true), (true, false), (false, false)]
                    .into_iter()
                    .any(|(central, hq)| (r.accepts)(Spend::Run { central, hq }))
                    || self
                        .rig()
                        .chain(self.hand)
                        .filter_map(|p| p.id)
                        .any(|t| t != id && (r.accepts)(Spend::Ability(t)))
                    || self.hand.iter().filter_map(|p| p.id).any(|t| {
                        t != id
                            && t.card().cost.unwrap_or_default() > 0
                            && (r.accepts)(Spend::Install(t))
                    }))
        });
        if recurring && !assignment && !draws_pay && !filter && self.opponent.is_some() {
            use trace7_rules::cards::bonuses::CreditScope;
            // Restricted recurring money won't fund an entry fee, steal,
            // or event. Keep a cash reserve when buying it for future use.
            if matches!(
                d.credit_scope,
                CreditScope::ProgramOrHardwareInstall
                    | CreditScope::Program
                    | CreditScope::Icebreaker
            ) {
                let base =
                    if id.card().has_subtype("console") {
                        if self.hand.iter().filter_map(Seen::print).any(|p| {
                            p.card().kind == Kind::Program && self.grip_install(p).space() < 0
                        }) {
                            71
                        } else {
                            60
                        }
                    } else {
                        56
                    };
                return self.priced(base - 14 * i64::from(self.credits - price < 3), price);
            }
        }
        if self.level == ARCHITECT && !assignment && (filter || recurring || draws_pay) {
            return 71;
        }
        if assignment || draws_pay || filter || recurring {
            let reserve = (4 - self.credits + price).clamp(0, price.max(0));
            let base = if assignment { 90 } else { 76 };
            return base - 2 * price - 5 * reserve;
        }
        if self.opponent.is_some() && self.view.heist.is_none() {
            let console = id.card().has_subtype("console");
            // A console whose benefit targets an opposing installation
            // can wait for a target or an actual memory shortage.
            if console && let Some(t) = d.board_target.filter(|t| t.side.is_corp()) {
                use trace7_rules::{cards::selection::BoardCard, observation::Orientation};
                let ready = self.view.servers.iter().any(|site| {
                    let remote = !matches!(site.id.as_str(), "hq" | "rd" | "archives");
                    site.ice
                        .iter()
                        .map(|p| (p, true))
                        .chain(site.root.iter().map(|p| (p, false)))
                        .any(|(p, ice)| {
                            let faceup = p.rezzed || p.orientation == Some(Orientation::Faceup);
                            (t.filter)(BoardCard {
                                print: p.id,
                                ice,
                                remote,
                                rezzed: p.rezzed,
                                faceup,
                            })
                        })
                });
                if !ready {
                    return 0;
                }
            }
            let access = d.timing.first_mark_breach.is_some()
                || d.reaction(Event::LeftRdCard).is_some()
                    && d.install_power().is_some_and(|n| n > 0);
            let draw = effects(id, Event::Stolen).any(|e| matches!(e, Effect::Draw(1..)));
            let income = effects(id, Event::Stolen).any(|e| matches!(e, Effect::Gain(1..)));
            if console || access || draw || income {
                let base = if console { 600 } else { 285 };
                return self.delayed_setup(
                    id.card(),
                    price,
                    base + 260 * i64::from(access)
                        + 135 * i64::from(draw)
                        + 130 * i64::from(income),
                );
            }
        }
        0
    }

    /// For a single discounted installation, price the same legal
    /// purchase twice. Use the discount only for meaningful savings
    /// that do not consume a needed defense.
    pub(crate) fn via_discount(
        &self,
        d: &Definition,
        launch: Option<&Offer>,
    ) -> Option<(usize, i64)> {
        use trace7_rules::cards::{RunnerEffect, selection::GripInstall};
        let sponsor = launch.filter(|a| a.kind == OfferKind::Ability);
        let line = if let Some(a) = sponsor {
            let mode = a.direct_ability()?;
            if !matches!(mode.cost, Cost::Click(1)) || mode.extra.is_some() {
                return None;
            }
            mode.effects()
        } else {
            d.play
        };
        let [Effect::Runner(RunnerEffect::DiscountInstall { cards, amount, .. })] = line else {
            return None;
        };
        if self.level != ARCHITECT
            || *amount <= 1
            || !matches!(
                cards,
                GripInstall::Any | GripInstall::Equipment | GripInstall::Resources
            )
        {
            return None;
        }
        // Only a consumed event in the grip costs a card. A sponsor stays
        // in play but can trigger damage after the new card is installed.
        let extra = if let Some(a) = sponsor {
            let mut damage = 0;
            for e in trace7_rules::cards::effects(a.id?, trace7_rules::Event::SponsoredInstall) {
                match e {
                    Effect::Damage(trace7_rules::cards::behavior::Damage::Core, _) => return None,
                    Effect::Damage(_, n) => damage += i64::from(n),
                    _ => return None,
                }
            }
            damage
        } else {
            i64::from(
                launch.is_some_and(|a| self.hand.iter().any(|p| Some(&p.uid) == a.card.as_ref())),
            )
        };
        self.view
            .offers
            .iter()
            .enumerate()
            .rev()
            .filter_map(|(i, o)| {
                if o.secondary || o.play_warning || o.early_answer {
                    return None;
                }
                let card = printed(o)?;
                let suitable = match cards {
                    GripInstall::Any => {
                        matches!(card.kind, Kind::Program | Kind::Hardware | Kind::Resource)
                    }
                    GripInstall::Resources => card.kind == Kind::Resource,
                    _ => matches!(card.kind, Kind::Hardware | Kind::Program),
                };
                if !suitable {
                    return None;
                }
                let saved = if let Some(event) = launch {
                    // Basic installs omit the implicit action click from
                    // their price terms. Event terms quote it explicitly.
                    if o.kind != OfferKind::Play || event.click_cost > o.click_cost.max(1) {
                        return None;
                    }
                    let saved = cost(o).min(i64::from(*amount)) - cost(event);
                    let change = self.visible_install(o.id?, o.card.as_deref());
                    let grip = i64::from(change.entry_grip()) - extra;
                    let cash = self.credits - cost(o) + saved;
                    if saved < 2
                        || grip < 0
                        || cash < 0
                        || sponsor.is_some()
                            && (self.net_exposed(grip, false)
                                || self.tag_damage_at(self.view.runner.tags, true) > grip
                                || self.cash_price(cash, saved) <= self.grip_price(grip, extra))
                        || self.response_risk(grip, cash, self.steal_threat())
                    {
                        return None;
                    }
                    saved
                } else {
                    if o.pick_purpose != Some(PickPurpose::Install) {
                        return None;
                    }
                    // These offers already use the reduced price.
                    (i64::from(card.cost.unwrap_or_default()) - cost(o))
                        .clamp(0, i64::from(*amount))
                };
                let base = self.play(o);
                (base > 0).then_some((i, base + 4 * saved))
            })
            .max_by_key(|(_, value)| *value)
    }

    /// Count distinct tools still to install. A completed rig cannot
    /// recover the clicks spent opening and cashing out the source.
    fn equipment_rebates(&self, id: PrintId) -> Option<i64> {
        use trace7_rules::cards::{Event, effects};
        let load = effects(id, Event::EquipmentInstalled).find_map(|e| match e {
            Effect::Load(n) if n > 0 => Some(i64::from(n)),
            _ => None,
        })?;
        let stack = self.remaining_stack();
        let held = self.hand.iter().filter_map(|p| p.id);
        let pending = stack
            .iter()
            .flat_map(|list| list.iter().filter_map(|(&id, &n)| (n > 0).then_some(id)));
        let equipment = held
            .chain(pending)
            .filter(|p| {
                matches!(p.card().kind, Kind::Hardware | Kind::Program)
                    && !self.installed(&p.card().id)
            })
            .collect::<std::collections::BTreeSet<_>>();
        // Without a complete registration, allow one new tool per
        // eight remaining cards. This is an estimate, never spendable cash.
        let unknown = stack
            .is_none()
            .then_some(self.view.runner.deck / 8)
            .unwrap_or(0);
        Some(load * (equipment.len() as i64 + unknown))
    }

    /// An accumulating run bank pays on initiation, after event
    /// and entry charges but before the first encounter. Read the
    /// threshold and payout from the same instructions as the engine.
    fn run_bank(d: &Definition) -> Option<(trace7_rules::cards::economy::Bank, i64)> {
        use trace7_rules::cards::{Event, economy::Income};
        d.income_on(Event::RunStarted).find_map(|income| {
            let Income::Accumulate(bank) = income else {
                return None;
            };
            match bank.payout {
                [Effect::TakeAll, Effect::TrashSelf] => Some((bank, 0)),
                [Effect::TakeAll, Effect::TrashSelf, Effect::Draw(n)] => {
                    Some((bank, i64::from(*n)))
                }
                _ => None,
            }
        })
    }

    pub(super) fn mature_run_banks(&self) -> impl Iterator<Item = (&Seen, i64, i64)> {
        self.rig()
            .filter(|p| !p.suppressed && p.counters.credit > 0)
            .filter_map(|p| {
                let (bank, draw) = Self::run_bank(rules(p)?)?;
                bank.pays(p.counters.credit.try_into().ok()?).then_some((
                    p,
                    p.counters.credit + i64::from(bank.load),
                    draw,
                ))
            })
    }

    /// A loaded campaign may let us spend its balance on a purchase
    /// before the scheduled payouts. The two uses share one balance.
    pub(super) fn campaign_income(&self, id: PrintId, d: &Definition, price: i64) -> Option<i64> {
        use crate::income::AssetBank;
        use trace7_rules::cards::{Event, bonuses::Spend, effects};
        if self.level != ARCHITECT || id.card().kind != Kind::Resource {
            return None;
        }
        let load = effects(id, Event::Installed).find_map(|e| match e {
            Effect::Load(n) if n > 0 => Some(i64::from(n)),
            _ => None,
        })?;
        let horizon = || {
            self.view
                .corp
                .deck
                .min(if self.corp_match_point() { 2 } else { 5 })
        };
        if let Some((bank, _)) = Self::run_bank(d) {
            // Allow one run per turn for an investment, not a
            // guaranteed receipt. Only a mature copy funds passage.
            let target = i64::from(bank.target);
            return Some(
                if load + horizon() * i64::from(bank.load) >= target && target - price > 1 {
                    71
                } else {
                    0
                },
            );
        }
        let bank @ AssetBank::Campaign { .. } = AssetBank::read(id)? else {
            return None;
        };
        let turns = horizon();
        let early = d.hosted_credits.map_or(0, |spend| {
            self.hand
                .iter()
                .filter_map(|p| p.id)
                .filter(|&p| p != id && !self.installed(p.name()) && spend(Spend::Install(p)))
                .map(|p| i64::from(p.card().cost.unwrap_or_default()))
                .max()
                .unwrap_or(0)
                .min(load)
        });

        let profit = early + bank.surplus(turns, load - early) - price;
        Some(if profit <= 1 {
            0
        } else if d.hosted_credits.is_none() {
            // Ordinary campaign priority, including other copies on
            // their own clock. The cash arrives only on later turns.
            71
        } else {
            self.priced(Self::cash_bid(profit), (price - early).max(0))
        })
    }

    pub(super) fn setup_priority(&self, a: &Offer, d: &Definition) -> Option<i64> {
        if let Some(value) = a.id.and_then(|id| self.campaign_income(id, d, cost(a))) {
            return Some(value);
        }
        let easy = self.level == APPRENTICE;
        let hard = self.level == ARCHITECT;
        if let Some(rank) = a.id.and_then(|id| self.savings_install(id, cost(a))) {
            return Some(self.priced(rank, cost(a)));
        }
        if hard
            && let Some(gain) =
                a.id.and_then(|id| economy::loaded_payout(id, || self.fresh_virus_bonus(id)))
        {
            let profit = gain - cost(a);
            if profit > 1 {
                return Some(Self::cash_bid(profit));
            }
        }
        if a.id.is_some_and(|id| runs::run_event_refund(id) > 0) {
            return Some(self.priced(78, cost(a)));
        }
        if hard
            && d.host_move.is_some()
            && d.modifiers
                .iter()
                .any(|m| matches!(m, Modifier::HostServerRezTax(_)))
        {
            return self.mobile_install(a);
        }
        if let Some(value) = a.id.and_then(|id| self.virus_support(id, d, cost(a))) {
            return Some(value);
        }
        if let Some(value) = a.id.and_then(|id| self.mill_install(id, d)) {
            return Some(value);
        }
        if hard && let Some(id) = a.id {
            use trace7_rules::cards::{Event, effects};
            if d.abilities
                .iter()
                .any(|ability| ability.central_access_target().is_some())
                && effects(id, Event::HqOrRdEndedWithoutSteal)
                    .any(|e| matches!(e, Effect::Runner(RunnerEffect::Power(1..))))
                && (self.view.corp.deck > 1 || self.view.corp.hand_size > 1)
            {
                return Some(self.priced(77, cost(a)));
            }
            if let Some(rebates) = self.equipment_rebates(id) {
                let profitable = rebates > cost(a) + 2;
                return Some(if profitable {
                    self.priced(65, cost(a))
                } else {
                    0
                });
            }
        }
        if let Some(sale) = sale(d) {
            let Sale::PrintedAndDraw(trade) = sale else {
                return Some(65);
            };
            // Value a first-run trade only when the rig can repay the setup.
            // Keep the full install price in the attack budget.
            let ready = self.clicks > a.click_cost
                && !self.view.runner.ran_this_turn
                && self.view.rig.iter().any(|p| {
                    self.retains(p)
                        && self
                            .printed_sale_value(trade, p)
                            .is_some_and(|value| value >= cost(a))
                });
            return Some(if ready { self.priced(65, cost(a)) } else { 0 });
        }
        // Preserve a discounted heap swap until the legal trade and
        // encounter menus show whether the sacrificed coverage is spare.
        if d.heap_install.is_some_and(|h| h.discount > 0)
            && d.abilities.iter().any(|a| {
                a.requirement == Some(trace7_rules::cards::ability::Requirement::ProgramTrade)
            })
        {
            return Some(self.priced(60, cost(a)));
        }
        if free_recovery(d) {
            let short = hard && self.credits - cost(a) < 3;
            return Some(self.priced(if short { 51 } else { 65 }, cost(a)));
        }
        if d.modifiers
            .iter()
            .any(|m| matches!(m, Modifier::ExtraBreach(_, 1..)))
        {
            return Some(self.price_install(77, cost(a), a.id));
        }
        // A tutor reserves its search fee for a later decision. A finite
        // breaker is loaded when installed, with no per-break credit fee.
        if let Some(id) = a.id
            && (development::repeatable(id) || d.program_search_fee().is_some())
            && self
                .income_purchase()
                .is_some_and(|(source, _)| source == id)
        {
            return Some(if development::repeatable(id) {
                120
            } else {
                100
            });
        }
        if d.program_search_fee().is_some() {
            if self.pressure_tutor_target(a).is_some() {
                return Some(91);
            }
            return Some(self.priced(60, cost(a)));
        }
        if d.abilities.iter().any(|ability| {
            matches!(ability.cost, Cost::Power(1..))
                && matches!(
                    ability.encounter(),
                    Some(trace7_rules::cards::ability::Encounter::ManualBreak(_))
                )
        }) {
            return Some(self.priced(65, cost(a)));
        }
        if let Some(payout) = d.ai.iter().find_map(|h| match *h {
            Hint::Setup(Setup::LoadIncome) => Some(if easy { 44 } else { 31 }),
            Hint::Setup(Setup::SellCounters) => Some(71),
            Hint::RunFunding => Some(if hard { 75 } else { 53 }),
            _ => None,
        }) {
            return Some(payout);
        }
        if d.income_abilities().next().is_some() {
            return Some(76);
        }
        if let Some(score) = self.synergy_priority(a) {
            return Some(score);
        }
        if let Some(score) = self.support_value(d, cost(a)) {
            return Some(score);
        }
        if allocation::weakener(d) {
            // Each otherwise useful central run can also buy strength
            // for a fixed-strength breaker or finish off a hosted ice.
            use trace7_rules::cards::ice::Pump;
            let paired = self
                .rig()
                .chain(self.hand)
                .filter_map(|p| p.live_text())
                .any(|partner| {
                    allocation::host_threshold(partner).is_some()
                        || partner
                            .breaker
                            .is_some_and(|b| matches!(b.pump, Pump::Fixed(0)))
                });
            let charges = a.id.is_some_and(|id| {
                boundary::virus_on_central(&Seen {
                    id: Some(id),
                    ..Default::default()
                }) > 0
            });
            let mills = a.id.is_some_and(|p| p.card().has_subtype("virus"))
                && self.view.corp.deck > 0
                && self.identities().any(|p| {
                    trace7_rules::cards::effects(
                        p.print,
                        trace7_rules::cards::Event::VirusInstalled,
                    )
                    .any(|e| matches!(e, Effect::TrashTopRd))
                });
            return Some(if hard && (mills || paired && charges) {
                self.priced(76, cost(a)).max(38)
            } else {
                38
            });
        }
        // Passive income arrives later and may depend on an opponent
        // or a second card. Use printed cost for the long-term valuation,
        // and the quoted price for the immediate cash constraint.
        if let Some((draw, credits)) = d.ai.iter().find_map(|h| match h {
            Hint::Setup(Setup::DelayedIncome) => {
                let income = d.rig_income();
                Some((income.draw, income.credits))
            }
            Hint::ExtraDraw if printed(a).is_some_and(|face| face.has_subtype("console")) => {
                Some((true, false))
            }
            _ => None,
        }) {
            let face = printed(a)?;
            let base = if face.has_subtype("console") {
                600
            } else {
                285
            };
            let value = base + 135 * i64::from(draw) + 130 * i64::from(credits);
            return Some(self.delayed_setup(face, cost(a), value));
        }
        let stored = d.storage.is_some() && a.id.and_then(cross_access::stored_hq_access).is_some();
        if self.opponent.is_some() && self.view.heist.is_none() {
            if stored {
                return Some(self.delayed_setup(printed(a)?, cost(a), 285 + 260));
            }
            if d.prevention.is_some()
                && trace7_rules::cards::effects(
                    a.id?,
                    trace7_rules::cards::Event::BeforeEncounterAbility,
                )
                .any(|e| matches!(e, Effect::PreventEncounter(_)))
            {
                return Some(self.delayed_setup(printed(a)?, cost(a), 285));
            }
        }
        let access = stored
            || d.ai
                .iter()
                .any(|h| matches!(h, Hint::Setup(Setup::GrowingAccess) | Hint::ExtraAccess));
        let discount = d
            .modifiers
            .iter()
            .any(|m| matches!(m, Modifier::FirstProgramDiscount(_)));
        let draw = d.ai.iter().any(|h| matches!(h, Hint::ExtraDraw));
        if hard
            && draw
            && let Some(value) = self.basic_draw_install(d, cost(a))
        {
            return Some(value);
        }
        let score = if access {
            if easy {
                39
            } else if hard {
                79
            } else {
                63
            }
        } else if discount || draw {
            let build = if self.breaker_count() < 2 { 54 } else { 27 };
            // The rebate is available to a new program this turn.
            build
                + if discount
                    && hard
                    && self
                        .hand
                        .iter()
                        .any(|p| printed(p).is_some_and(|card| card.kind == Kind::Program))
                {
                    9
                } else {
                    0
                }
        } else {
            return None;
        };
        Some(self.price_install(score, cost(a), a.id.filter(|_| access)))
    }

    pub(super) fn payout_priority(&self, a: &Offer, d: &Definition) -> Option<i64> {
        let uid = a.card.as_deref()?;
        let p = self.rig().find(|p| p.uid == uid)?;
        let saving = self.credits < self.money_goal();
        if let Some(rank) = self.deposit_priority(a, d, p, saving) {
            return Some(rank);
        }
        if let Some(ability) = a.direct_ability()
            && let Some(payout) = ability.payout
        {
            return Some(match payout {
                Payout::FromCounters(_) => {
                    let available = payout.amount(p.counters.credit);
                    if available >= 3 {
                        if self.credits < 13 { 77 } else { 30 }
                    } else if available > 1 && saving {
                        76
                    } else {
                        0
                    }
                }
                Payout::TakeAllPlus(_) => {
                    // Preserve a growing fund for a larger withdrawal.
                    // Planning a specific purchase can still spend it now.
                    let growing = self.level == ARCHITECT
                        && p.counters.credit < 4
                        && p.id
                            .and_then(|id| self.equipment_rebates(id))
                            .is_some_and(|n| n > 0);
                    if saving && p.counters.credit >= 2 && !growing {
                        74
                    } else {
                        0
                    }
                }
                Payout::Fixed(_)
                    if ability.effects().iter().any(|e| {
                        matches!(
                            e,
                            Effect::Runner(RunnerEffect::Response(
                                trace7_rules::cards::Response::RemoveTags(_)
                            ))
                        )
                    }) =>
                {
                    if self.view.runner.tags > 0 {
                        105
                    } else if payout.amount(0) > 1 && a.click_cost == 1 && cost(a) == 0 {
                        // If a credit would fund a held play, the safe
                        // withdrawal funds it at least as quickly.
                        68.max(self.credit_for_play() + 1)
                    } else {
                        68
                    }
                }
                Payout::Fixed(_)
                    if ability
                        .effects()
                        .iter()
                        .any(|e| matches!(e, Effect::Tag(_) | Effect::UnpreventableTag(_))) =>
                {
                    // Do not buy a larger payout with a lethal last-click
                    // tag. Compare the same public punishment as a clear.
                    if self.level == ARCHITECT && self.clicks <= a.click_cost {
                        let runner = &self.view.runner;
                        let tags = runner.tags
                            + ability
                                .effects()
                                .iter()
                                .map(|e| match e {
                                    Effect::Tag(n) => i64::from(*n),
                                    Effect::UnpreventableTag(n) => i64::from(*n),
                                    _ => 0,
                                })
                                .sum::<i64>();
                        if self.fatal_tag_swap(tags)
                            || self.tag_damage_at(tags, true)
                                > (runner.hand_size as i64).min(runner.limit)
                        {
                            return Some(-1000);
                        }
                    }
                    let benefits = self
                        .rig()
                        .filter_map(rules)
                        .any(|d| d.tagged_central_access().is_some());
                    if benefits { 90 } else { 74 }
                }
                Payout::Fixed(_) => {
                    if self.profitable_ability(a) {
                        103
                    } else if self.opponent.is_some()
                        && saving
                        && cost(a) == 0
                        && matches!(ability.cost, Cost::Click(1))
                        && matches!(ability.effects(), [Effect::Gain(2..)])
                    {
                        // A repeatable payout can wait. Once funded,
                        // compare the next activation with a productive
                        // breach or install instead of banking up to the
                        // whole target before playing.
                        if self.level == ARCHITECT && p.id.is_some_and(development::repeatable) {
                            self.repeatable_income_bid(self.credits)
                        } else {
                            68
                        }
                    } else {
                        0
                    }
                }
            });
        }
        d.ai.iter().find_map(|hint| match *hint {
            Hint::Setup(Setup::LoadIncome) => Some(if p.counters.credit == 0 { 39 } else { 0 }),
            Hint::Setup(Setup::SellCounters) => Some(if saving && p.counters.virus >= 3 {
                73
            } else {
                0
            }),
            _ => None,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::position;
    use trace7_rules::{Side::Runner, id};

    fn play(name: &str) -> Offer {
        let print = id(name).unwrap();
        Offer {
            kind: OfferKind::Play,
            card: Some(name.to_owned()),
            id: Some(print),
            credit_cost: i64::from(print.card().cost.unwrap_or(0)),
            click_cost: 1,
            ..Default::default()
        }
    }

    fn opening(offers: Vec<Offer>) -> Observation {
        let mut v = position(Runner, "action");
        v.runner.credits = 5;
        v.runner.clicks = 4;
        v.runner.limit = 5;
        v.runner.deck = 24;
        for a in &offers {
            if let Some(id) = a.id {
                v.hand.push(Seen {
                    uid: id.name().into(),
                    id: Some(id),
                    ..Default::default()
                });
            }
        }
        v.runner.hand_size = v.hand.len() as _;
        v.offers = offers;
        v
    }

    #[test]
    fn accept_a_tutored_breaker_install_but_not_an_unrecognized_optional_cost() {
        let mut v = position(Runner, "choice");
        v.offers = [false, true]
            .map(|answer| Offer {
                kind: OfferKind::Choice,
                answer: Some(answer),
                ..Default::default()
            })
            .into();
        let ctx = Context {
            level: 1,
            practice: true,
            ..Default::default()
        };
        let pick = |v: &Observation| crate::decide(v, &Memory::default(), ctx).unwrap().index;
        assert_eq!(pick(&v), 0);
        v.focus = Some(Seen {
            id: Some(id("mutual_favor").unwrap()),
            ..Default::default()
        });
        assert_eq!(pick(&v), 1);
    }

    #[test]
    fn one_hundredth_of_a_point_separates_early_income_from_a_run() {
        let mut run = play("tread_lightly");
        run.run_targets = vec!["rd".into()];
        let mut v = opening(vec![run, play("smartware_distributor")]);
        v.hand.push(Seen::default());
        v.corp.credits = 8;
        v.corp.deck = 20;
        v.servers.push(Server {
            id: "rd".into(),
            ice: vec![Seen::default()],
            ..Default::default()
        });
        let list = List::from([(id("conduit").unwrap(), 1)]);
        let ctx = Context {
            practice: true,
            own: Some(&list),
            level: APPRENTICE,
            ..Default::default()
        };
        let pick = |v: &Observation| crate::decide(v, &Memory::default(), ctx).unwrap().index;
        // 4.55 for R&D, +0.45 synergy, +0.65 rez tax, -0.90
        // uncertainty, -0.36 fee. 4.39 loses to the 4.40 install.
        assert_eq!(pick(&v), 1);
        // With the Corp unable to rez through the tax, the risk drops.
        v.corp.credits = 2;
        assert_eq!(pick(&v), 0);
    }

    #[test]
    fn facedown_advancement_is_a_route_risk_before_it_is_a_reason_to_draw() {
        let mut v = opening(vec![
            Offer {
                kind: OfferKind::Draw,
                ..Default::default()
            },
            play("red_team"),
        ]);
        v.hand.push(Seen::default());
        v.hand.push(Seen::default());
        let mut hidden = Seen::default();
        hidden.counters.advancement = 2;
        v.servers.push(Server {
            id: "remote1".into(),
            root: vec![hidden],
            ..Default::default()
        });
        for level in [APPRENTICE, 1] {
            let ctx = Context {
                practice: true,
                level,
                ..Default::default()
            };
            assert_eq!(crate::decide(&v, &Memory::default(), ctx).unwrap().index, 1);
        }
    }

    #[test]
    fn tutor_for_the_registered_mix_until_a_visible_stop_needs_a_specific_answer() {
        let mut v = position(Runner, "choice");
        v.focus = Some(Seen {
            id: Some(id("mutual_favor").unwrap()),
            ..Default::default()
        });
        for name in ["cleaver", "unity"] {
            v.offers.push(Offer {
                kind: OfferKind::Select,
                card_pick: true,
                id: Some(id(name).unwrap()),
                ..Default::default()
            });
        }
        v.offers.push(Offer {
            kind: OfferKind::Choice,
            mode: Some("decline".into()),
            ..Default::default()
        });
        let list = List::from([(id("palisade").unwrap(), 1), (id("whitespace").unwrap(), 3)]);
        let ctx = Context {
            level: ARCHITECT,
            practice: true,
            opponent: Some(&list),
            ..Default::default()
        };
        let pick = |v: &Observation| crate::decide(v, &Memory::default(), ctx).unwrap().index;
        assert_eq!(pick(&v), 1);
        v.servers.push(Server {
            id: "rd".into(),
            ice: vec![Seen {
                id: Some(id("palisade").unwrap()),
                rezzed: true,
                ..Default::default()
            }],
            ..Default::default()
        });
        assert_eq!(pick(&v), 0);
    }

    #[test]
    fn tutoring_prioritizes_missing_tools_when_the_barrier_answer_is_already_in_the_grip() {
        let mut v = position(Runner, "choice");
        v.focus = Some(Seen {
            id: play("mutual_favor").id,
            ..Default::default()
        });
        for name in ["cleaver", "unity"] {
            v.offers.push(Offer {
                kind: OfferKind::Select,
                card_pick: true,
                id: play(name).id,
                ..Default::default()
            });
        }
        v.hand.push(Seen {
            id: play("cleaver").id,
            ..Default::default()
        });
        v.offers.push(Offer {
            kind: OfferKind::Choice,
            mode: Some("decline".into()),
            ..Default::default()
        });
        for (level, expected) in [(APPRENTICE, 0), (1, 1)] {
            let ctx = Context {
                level,
                practice: true,
                ..Default::default()
            };
            assert_eq!(
                crate::decide(&v, &Memory::default(), ctx).unwrap().index,
                expected
            );
        }
        // A second copy in the grip makes both targets less important,
        // but searching for a usable backup still beats shuffling only.
        v.hand.push(Seen {
            id: play("unity").id,
            ..Default::default()
        });
        let ctx = Context {
            level: 1,
            practice: true,
            ..Default::default()
        };
        assert_eq!(crate::decide(&v, &Memory::default(), ctx).unwrap().index, 0);
    }

    #[test]
    fn preparation_draw_only_changes_a_run_when_it_can_cover_the_ambush() {
        let mut v = opening(vec![
            Offer {
                kind: OfferKind::Draw,
                click_cost: 1,
                ..Default::default()
            },
            play("red_team"),
            Offer {
                kind: OfferKind::Run,
                server: Some("remote1".into()),
                click_cost: 1,
                ..Default::default()
            },
        ]);
        let mut hidden = Seen::default();
        hidden.counters.advancement = 2;
        v.servers.push(Server {
            id: "remote1".into(),
            root: vec![hidden],
            ..Default::default()
        });
        let ctx = Context {
            level: 1,
            practice: true,
            ..Default::default()
        };
        let pick = |v: &Observation| crate::decide(v, &Memory::default(), ctx).unwrap().index;
        v.hand.resize_with(2, Seen::default);
        assert_eq!(pick(&v), 1);
        v.hand.push(Seen::default());
        assert_eq!(pick(&v), 0);
        v.runner.clicks = 1;
        assert_eq!(pick(&v), 1);
        v.hand.push(Seen::default());
        assert_eq!(pick(&v), 2);
    }

    #[test]
    fn refill_before_spending_the_last_card_if_the_play_can_wait() {
        let mut v = opening(vec![
            play("sure_gamble"),
            Offer {
                kind: OfferKind::Draw,
                click_cost: 1,
                ..Default::default()
            },
        ]);
        let list = List::from([(id("hedge_fund").unwrap(), 8)]);
        let pick = |v: &Observation| {
            crate::decide(
                v,
                &Memory::default(),
                Context {
                    practice: true,
                    level: ARCHITECT,
                    opponent: Some(&list),
                    ..Default::default()
                },
            )
            .unwrap()
            .index
        };
        v.runner.clicks = 3;
        assert_eq!(pick(&v), 1);
        v.runner.clicks = 1;
        assert_eq!(pick(&v), 0);
    }

    #[test]
    fn an_even_cost_event_only_covers_an_odd_grip_when_it_stays_in_hand() {
        let mut v = opening(vec![]);
        v.corp.hand_size = 1;
        let card = |name: &str| Seen {
            id: play(name).id,
            ..Default::default()
        };
        let mut damage = Row::default();
        damage.effect.extra_condition = Some("endOnOddCost");
        v.servers.push(Server {
            id: "hq".into(),
            ice: vec![Seen {
                rezzed: true,
                subs: vec![damage],
                ..card("diviner")
            }],
            ..Default::default()
        });
        let can_run = |v: &Observation, via: Option<&str>| {
            let memory = Memory::default();
            let seat = Seat::new(
                v,
                &memory,
                Context {
                    level: ARCHITECT,
                    practice: true,
                    ..Default::default()
                },
            );
            let offer = via.map_or_else(
                || Offer {
                    kind: OfferKind::Run,
                    click_cost: 1,
                    ..Default::default()
                },
                play,
            );
            seat.offered_route(&offer, "hq") > 0
        };
        v.hand.resize_with(3, || card("sure_gamble"));
        assert!(!can_run(&v, None));
        v.hand.push(card("jailbreak"));
        assert!(can_run(&v, None));
        assert!(!can_run(&v, Some("jailbreak")));
        v.rig.push(card("buzzsaw"));
        assert!(can_run(&v, Some("jailbreak")));
        v.runner.credits = 0;
        assert!(
            !can_run(&v, None),
            "save to break instead of risking a stop"
        );
        v.runner.credits = 2;
        assert!(can_run(&v, None));
    }

    #[test]
    fn run_credits_cannot_keep_the_pool_above_a_conditional_stop() {
        let mut v = position(Runner, "choice");
        v.corp.deck = 10;
        let event = play("overclock");
        v.focus = Some(Seen {
            id: event.id,
            ..Default::default()
        });
        v.pending_run = Some(*event.run_start().unwrap().run);
        for name in ["archives", "rd"] {
            v.servers.push(Server {
                id: name.into(),
                ..Default::default()
            });
            v.offers.push(Offer {
                kind: OfferKind::Choice,
                pick_purpose: Some(PickPurpose::Run),
                mode: Some(name.into()),
                ..Default::default()
            });
        }
        v.servers[1]
            .ice
            .push(crate::tests::rezzed_ice("whitespace", "inner"));
        let ctx = Context {
            level: 1,
            practice: true,
            ..Default::default()
        };
        let pick = |v: &Observation| crate::decide(v, &Memory::default(), ctx).unwrap().index;
        v.runner.credits = 9;
        assert_eq!(pick(&v), 0);
        v.runner.credits = 10;
        assert_eq!(pick(&v), 1);
        v.servers[1]
            .ice
            .push(crate::tests::rezzed_ice("whitespace", "outer"));
        assert_eq!(pick(&v), 0);
    }

    #[test]
    fn destination_can_use_the_pending_events_temporary_credits_only_once() {
        let mut v = position(Runner, "choice");
        for target in ["rd", "remote1"] {
            v.offers.push(Offer {
                kind: OfferKind::Choice,
                pick_purpose: Some(PickPurpose::Run),
                mode: Some(target.into()),
                ..Default::default()
            });
            v.servers.push(Server {
                id: target.into(),
                ..Default::default()
            });
        }
        v.corp.deck = 12;
        v.runner.credits = 1;
        v.rig.push(Seen {
            id: play("cleaver").id,
            ..Default::default()
        });
        v.servers[1].root.push(Seen::default());
        let mut row = Row::default();
        row.effect.end = Some("run");
        v.servers[1].ice.push(Seen {
            id: play("palisade").id,
            rezzed: true,
            strength: Some(5),
            subs: vec![row],
            ..Default::default()
        });
        let ctx = Context {
            level: 1,
            practice: true,
            ..Default::default()
        };
        let pick = |v: &Observation| crate::decide(v, &Memory::default(), ctx).unwrap().index;
        assert_eq!(pick(&v), 0);
        let event = play("overclock");
        v.focus = Some(Seen {
            id: event.id,
            ..Default::default()
        });
        assert_eq!(pick(&v), 0, "a source alone cannot grant run credits");
        v.pending_run = Some(*event.run_start().unwrap().run);
        assert_eq!(pick(&v), 1);
        v.servers[1].ice[0].strength = Some(10);
        assert_eq!(pick(&v), 0);
    }

    #[test]
    fn a_paid_event_revalues_centrals_at_the_destination_menu() {
        let mut event = play("tread_lightly");
        event.run_targets = vec!["hq".into(), "rd".into()];
        let mut v = opening(vec![event]);
        v.runner.clicks = 2;
        v.runner.credits = 9;
        v.corp.deck = 20;
        v.corp.hand_size = 4;
        v.rig.push(Seen {
            id: play("docklands_pass").id,
            ..Default::default()
        });
        v.servers = ["hq", "rd"]
            .map(|name| Server {
                id: name.into(),
                ..Default::default()
            })
            .into();
        let own = List::from([(id("conduit").unwrap(), 1)]);
        let list = List::from([(id("offworld_office").unwrap(), 3)]);
        let ctx = Context {
            level: ARCHITECT,
            practice: true,
            own: Some(&own),
            opponent: Some(&list),
            ..Default::default()
        };
        v.hand.resize_with(4, Seen::default);
        let memory = crate::memory_after(&v, &Memory::default(), ctx, 0).unwrap();
        v.runner.clicks -= 1;
        v.runner.credits -= cost(&v.offers[0]);
        v.focus = Some(v.hand.remove(0));
        v.pending_run = Some(*v.offers[0].run_start().unwrap().run);
        v.phase = "choice";
        v.offers = ["hq", "rd"]
            .map(|site| Offer {
                kind: OfferKind::Choice,
                pick_purpose: Some(PickPurpose::Run),
                mode: Some(site.into()),
                ..Default::default()
            })
            .into();
        let decision = crate::decide(&v, &memory, ctx).unwrap();
        assert_eq!(v.offers[decision.index].mode.as_deref(), Some("rd"));
    }

    #[test]
    fn a_second_discount_must_repay_its_price_after_the_first_rebate() {
        for (name, pays) in [("fermenter", false), ("gauss", true)] {
            let mut v = opening(vec![play("dzmz_optimizer")]);
            v.runner.deck = 4;
            v.rig.push(Seen {
                id: play("dzmz_optimizer").id,
                uid: "installed".into(),
                used: vec![true],
                ..Default::default()
            });
            let own = List::from([
                (id("dzmz_optimizer").unwrap(), 2),
                (id(name).unwrap(), 3),
                (id("deep_dive").unwrap(), 1),
            ]);
            let list = List::new();
            let ctx = Context {
                level: ARCHITECT,
                practice: true,
                own: Some(&own),
                opponent: Some(&list),
                ..Default::default()
            };
            let memory = Memory::default();
            let seat = Seat::new(&v, &memory, ctx);
            let candidate = &v.offers[0];
            assert_eq!(seat.rank(candidate) > 0, pays, "{name}");
            assert_eq!(seat.discard_from_grip(candidate) < 200, pays, "{name}");
        }
    }

    #[test]
    fn draw_before_a_modest_run_only_if_a_click_can_be_spared() {
        let mut v = opening(vec![
            Offer {
                kind: OfferKind::Draw,
                click_cost: 1,
                ..Default::default()
            },
            Offer {
                kind: OfferKind::Run,
                server: Some("hq".into()),
                click_cost: 1,
                ..Default::default()
            },
        ]);
        v.hand.resize_with(2, Seen::default);
        v.runner.clicks = 3;
        v.corp.hand_size = 4;
        v.rig.push(Seen {
            id: play("docklands_pass").id,
            ..Default::default()
        });
        v.servers.push(Server {
            id: "hq".into(),
            ..Default::default()
        });
        let list = List::from([(id("offworld_office").unwrap(), 3)]);
        let ctx = Context {
            level: ARCHITECT,
            practice: true,
            opponent: Some(&list),
            ..Default::default()
        };
        let pick = |v: &Observation| crate::decide(v, &Memory::default(), ctx).unwrap().index;
        assert_eq!(pick(&v), 0);
        v.runner.clicks = 1;
        assert_eq!(pick(&v), 1);
    }

    #[test]
    fn discard_spare_coverage_and_protect_the_last_copy_on_the_next_pick() {
        let mut p = super::super::fixtures::actions::access_position(serde_json::json!({
            "runner":{"hand":["buzzsaw","carmen","carmen","tread_lightly",
                              "sure_gamble","sure_gamble","sure_gamble"]}
        }));
        p.game.phase = trace7_rules::Phase::Discard;
        for name in ["carmen", "tread_lightly"] {
            assert_eq!(p.step().id, Some(id(name).unwrap()));
        }
    }

    #[test]
    fn discard_and_search_agree_on_missing_coverage_and_remaining_targets() {
        let list = List::from([(id("enigma").unwrap(), 3)]);
        let mut v = position(Runner, "choice");
        v.runner.deck = 1;
        for name in ["mutual_favor", "cleaver"] {
            v.hand.push(Seen {
                id: id(name).ok(),
                uid: name.into(),
                ..Default::default()
            });
            v.offers.push(Offer {
                kind: OfferKind::Select,
                id: id(name).ok(),
                card: Some(name.into()),
                pick_purpose: Some(PickPurpose::Discard),
                card_pick: true,
                ..Default::default()
            });
        }
        for (in_stack, discard) in [("unity", 1), ("sure_gamble", 0)] {
            let own = List::from([
                (id("mutual_favor").unwrap(), 1),
                (id("cleaver").unwrap(), 1),
                (id(in_stack).unwrap(), 1),
            ]);
            let ctx = Context {
                level: ARCHITECT,
                practice: true,
                opponent: Some(&list),
                own: Some(&own),
                ..Default::default()
            };
            let memory = Memory::default();
            let s = Seat::new(&v, &memory, ctx);
            assert_eq!(s.searchable_coverage(), Some(discard == 1));
            assert_eq!(crate::decide(&v, &memory, ctx).unwrap().index, discard);
        }
    }

    #[test]
    fn discard_a_single_run_before_losing_reusable_coverage() {
        let mut v = position(Runner, "choice");
        for name in ["carmen", "tread_lightly"] {
            let print = id(name).unwrap();
            v.hand.push(Seen {
                uid: name.into(),
                id: Some(print),
                ..Default::default()
            });
            v.offers.push(Offer {
                kind: OfferKind::Select,
                card_pick: true,
                card: Some(name.into()),
                id: Some(print),
                pick_purpose: Some(PickPurpose::Discard),
                ..Default::default()
            });
        }
        assert_eq!(crate::choose(&v, APPRENTICE), Ok(1));
        v.rig.push(Seen {
            id: Some(id("carmen").unwrap()),
            ..Default::default()
        });
        assert_eq!(crate::choose(&v, APPRENTICE), Ok(0));
    }

    #[test]
    fn a_second_hosted_program_is_useful_only_with_another_live_target() {
        use serde_json::json;
        for target in [false, true] {
            let mut p = super::super::fixtures::actions::access_position(json!({
                "runner":{"credits":11,"hand":["botulus","tread_lightly","tread_lightly",
                                               "sure_gamble","sure_gamble","sure_gamble"]},
                "corp":{"hand":["project_atlas"]},
                "servers":[
                    {"id":"hq","ice":if target {json!(["ice_wall"])}else{json!([])}},
                    {"id":"rd","ice":[{"id":"ice_wall",
                        "hosted":[{"id":"botulus","counters":{"virus":1}}]}]}
                ]
            }));
            p.opponent.insert(id("project_atlas").unwrap(), 3);
            p.game.phase = trace7_rules::Phase::Discard;
            p.game.runner.clicks = 0;
            let discard = if target { "tread_lightly" } else { "botulus" };
            assert_eq!(p.step().id, Some(id(discard).unwrap()));
        }
    }

    #[test]
    fn save_the_extra_click_cost_until_the_last_click() {
        let mut v = opening(vec![play("creative_commission"), play("telework_contract")]);
        let ctx = Context {
            level: ARCHITECT,
            practice: true,
            ..Default::default()
        };
        let pick = |v: &Observation| crate::decide(v, &Memory::default(), ctx).unwrap().index;
        assert_eq!(pick(&v), 1);
        v.runner.clicks = 1;
        assert_eq!(pick(&v), 0);
    }

    #[test]
    fn retain_the_first_reusable_access_or_draw_engine_over_a_single_run() {
        for engine in ["keyhole", "hq_interface", "dreamnet", "the_class_act"] {
            let mut p = super::super::fixtures::actions::access_position(serde_json::json!({
                "runner":{"credits":11,"hand":[engine,"tread_lightly","tread_lightly",
                                               "sure_gamble","sure_gamble","sure_gamble"]}
            }));
            p.game.phase = trace7_rules::Phase::Discard;
            assert_eq!(p.step().id, Some(id("tread_lightly").unwrap()), "{engine}");
        }
    }

    #[test]
    fn an_open_rd_beats_idle_setup_only_when_the_install_would_drain_the_reserve() {
        let mut v = opening(vec![
            play("verbal_plasticity"),
            Offer {
                kind: OfferKind::Run,
                server: Some("rd".into()),
                click_cost: 1,
                ..Default::default()
            },
        ]);
        v.servers.push(Server {
            id: "rd".into(),
            ..Default::default()
        });
        v.corp.deck = 30;
        let list = List::default();
        let ctx = Context {
            level: ARCHITECT,
            practice: true,
            opponent: Some(&list),
            ..Default::default()
        };
        let pick = |v: &Observation| crate::decide(v, &Memory::default(), ctx).unwrap().index;
        assert_eq!(pick(&v), 1);
        v.runner.credits = 12;
        assert_eq!(pick(&v), 0);
    }
}
