//! Plan a new installation before a temporary program returns to the
//! stack or after an installed breaker runs out of counters.
use super::*;

pub(super) fn repeatable(id: PrintId) -> bool {
    definition(id).is_some_and(|d| {
        d.abilities.iter().any(|a| {
            matches!(a.cost, Cost::Click(1))
                && !a.once
                && a.requirement.is_none()
                && matches!(a.effects(), [Effect::Gain(2..)])
        })
    })
}

fn recycle(card: &Seen) -> bool {
    card.returns_to_stack
        || card.counters.power == 0
            && rules(card)
                .and_then(|d| d.breaker)
                .is_some_and(|b| matches!(b.payment, BreakPayment::Power(_)))
}

/// A sale must not discard working counters or the cards on their host.
/// A recurring income card can still be sold on its last installment.
fn expendable(card: &Seen) -> bool {
    use trace7_rules::{
        cards::{Event, effects},
        observation::Orientation,
    };
    if !card.hosted.is_empty() || card.stored_count > 0 {
        return false;
    }
    if card.orientation == Some(Orientation::Facedown) {
        return true;
    }
    let (Some(id), Some(d)) = (card.id, rules(card)) else {
        return false;
    };
    (card.counters.virus == 0
        && (economy::loaded_income(id) || d.modifiers.contains(&Modifier::AccessTrashWithVirus)))
        || (card.counters.power == 0
            && d.breaker.is_some_and(|b| {
                matches!(b.payment, BreakPayment::Power(_)) && b.class != Class::Any
            }))
        || (d.ai.iter().any(|h| matches!(h, Hint::DeferredIncome))
            && effects(id, Event::TurnStarted)
                .any(|e| matches!(e, Effect::Take(n) if card.counters.credit <= i64::from(n))))
}

fn temporary(d: &Definition) -> bool {
    matches!(
        d.play,
        [Effect::Runner(RunnerEffect::SearchTemporaryProgram)]
    )
}
fn reinstall(d: &Definition) -> bool {
    d.ai.iter().any(|h| matches!(h, Hint::ReinstallProgram))
}

impl Seat<'_> {
    /// Reconsider physical copies at the replacement prompt. Never trade a
    /// powered source of income or the tool covering a visible defense.
    pub(super) fn replaceable_program(&self, uid: &str) -> bool {
        let Some(p) = self.rig().find(|p| p.uid == uid) else {
            return false;
        };
        if !p.hosted.is_empty() || p.stored_count != 0 {
            return false;
        }
        let Some(d) = rules(p) else { return false };
        if expendable(p) {
            return true;
        }
        if d.breaker.is_some() || !p.id.is_some_and(|id| id.card().kind == Kind::Program) {
            return false;
        }
        d.abilities.iter().any(|a| match (a.cost, a.encounter()) {
            (
                Cost::Power(_),
                Some(trace7_rules::cards::ability::Encounter::ManualBreak(breaks)),
            ) => !self.layers().any(|ice| {
                ice.rezzed
                    && printed(ice)
                        .is_some_and(|card| breaks(card, self.encounter_strength(ice) as i16))
            }),
            _ => a.program_search_fee().is_some(),
        })
    }

    pub(super) fn income_replacement(&self, a: &Offer) -> Option<i64> {
        let Some(trace7_rules::observation::Interaction::ReleaseProgram(candidates)) =
            &a.interaction
        else {
            return None;
        };
        if !a.id.is_some_and(economy::loaded_income) {
            return None;
        }
        Some(
            if candidates.iter().any(|uid| self.replaceable_program(uid)) {
                65 - 13 * i64::from(self.level == ARCHITECT)
            } else {
                0
            },
        )
    }

    pub(crate) fn sale_priority(&self, a: &Offer) -> Option<i64> {
        if !self
            .view
            .focus
            .as_ref()
            .and_then(rules)
            .is_some_and(setup::sells_rig)
        {
            return None;
        }
        if a.mode.as_deref() == Some("decline") {
            return Some(7);
        }
        if a.kind != "select" || a.pick_purpose != Some("trash") {
            return None;
        }
        let card = self
            .view
            .rig
            .iter()
            .find(|p| Some(&p.uid) == a.card.as_ref())?;
        Some(if expendable(card) { 80 } else { -1000 })
    }

    /// Restore a useful program only when the actual quote fits, with no
    /// sacrifice, host choice or loss of a working program.
    pub(crate) fn recover_income(&self, offer: &Offer) -> bool {
        use trace7_rules::observation::Interaction;
        let Some(Interaction::Recover {
            trade: false,
            programs,
        }) = &offer.interaction
        else {
            return false;
        };
        if self.view.run.is_some() || !rules(offer).is_some_and(setup::free_recovery) {
            return false;
        }
        let r = &self.view.runner;
        programs.iter().any(|quote| {
            quote.hosts.is_empty()
                && quote.credits + cost(offer) <= self.credits
                && r.memory + quote.memory <= r.max_memory
                && r.discard
                    .iter()
                    .find(|p| p.uid == quote.card)
                    .and_then(|p| p.id)
                    .is_some_and(|id| {
                        economy::loaded_income(id)
                            && !self.hand.iter().chain(self.rig()).any(|p| p.id == Some(id))
                    })
        })
    }

    /// Consider what the trade buys. Require an answer for every revealed
    /// dangerous layer and a usable pile. The other installed programs
    /// supply their existing coverage, so never retire a working breaker.
    fn recovered_coverage(
        &self,
        id: PrintId,
        retired: Option<&Seen>,
        bank: i64,
    ) -> Option<(i64, i64)> {
        let card = id.card();
        let b = definition(id)?.breaker?;
        if !matches!(b.payment, BreakPayment::Credits)
            || b.trash_after_run
            || self.installed(id.name())
        {
            return None;
        }
        let r = &self.view.runner;
        let old = retired.and_then(printed);
        let released = old.and_then(|p| p.memory).map_or(0, i64::from);
        if r.memory + i64::from(card.memory.unwrap_or_default()) > r.max_memory + released {
            return None;
        }
        let rebate = old.and_then(|p| p.cost).map_or(0, i64::from);
        let fee = (i64::from(card.cost.unwrap_or_default()) - rebate).max(0);
        let cash = bank - fee;
        let income = retired.is_some_and(|p| p.id.is_some_and(repeatable));
        if cash < 0 || (income && cash < self.money_goal()) {
            return None;
        }
        self.view
            .servers
            .iter()
            .filter_map(|site| {
                let rd = site.id == "rd";
                if !(rd && self.view.corp.deck > 0
                    || site.id == "hq" && self.view.corp.hand_size > 0)
                {
                    return None;
                }
                let mut uncovered = 0;
                let mut passage = 0;
                for ice in site
                    .ice
                    .iter()
                    .filter(|ice| ice.rezzed && horizon::impact(ice) > 0.)
                {
                    if let Some(price) = self.row_price(ice) {
                        passage += price;
                    } else {
                        passage += self.installed_passage(id, ice, site, retired)?;
                        uncovered += 1;
                    }
                }
                // Replacing recurring income should leave funds for another
                // breach. Unrezzed layers can still add costs after launch.
                if uncovered == 0 || cash < passage * (1 + i64::from(income)) {
                    return None;
                }
                let width = self.access_width(rd, Access::None, None);
                (width > 0).then_some((width * uncovered, -(fee + passage)))
            })
            .max()
    }

    fn trade_for_coverage(&self, bank: i64) -> Option<&Seen> {
        self.rig()
            .filter_map(|p| {
                let id = p.id?;
                if id.card().kind != Kind::Program
                    || !p.hosted.is_empty()
                    || p.stored_count > 0
                    || !(repeatable(id) || self.replaceable_program(&p.uid))
                {
                    return None;
                }
                let value = self
                    .view
                    .runner
                    .discard
                    .iter()
                    .filter_map(|target| self.recovered_coverage(target.id?, Some(p), bank))
                    .max()?;
                Some((p, (!repeatable(id), value)))
            })
            .max_by_key(|(_, value)| *value)
            .map(|(p, _)| p)
    }

    pub(super) fn rig_decision(&self) -> Option<usize> {
        let menu = &self.view.offers;
        let focus = self.view.focus.as_ref().and_then(rules);
        if let Some(run) = &self.view.run {
            if run.rezzed_on_approach
                && run.phase == "approach-ice"
                && self
                    .view
                    .runner
                    .active_identity
                    .and_then(definition)
                    .is_some_and(|d| {
                        d.triggers
                            .iter()
                            .any(|t| t.on == trace7_rules::cards::Event::EncounterAfterRez)
                    })
            {
                return menu.iter().position(|o| {
                    use trace7_rules::cards::selection::{RunnerPile, StorageStep};
                    o.kind == "ability"
                        && o.direct_ability().is_some_and(|a| {
                            matches!(a.cost, Cost::Pay(_))
                                && matches!(
                                    a.effects(),
                                    [Effect::RunnerPile(RunnerPile::Storage(
                                        StorageStep::SpendPower
                                    ))]
                                )
                        })
                });
            }
            return None;
        }
        if self.view.phase == "choice"
            && let Some(i) = focus.and_then(|d| self.stack_install_choice(d))
        {
            return Some(i);
        }
        if focus.is_some_and(setup::free_recovery)
            && let Some(i) = menu
                .iter()
                .position(|o| o.kind == "select" && o.id.is_some_and(economy::loaded_income))
        {
            return Some(i);
        }
        if self.clicks > 0
            && !self.view.active.is_corp()
            && self.view.phase == "response"
            && !self.rig().any(|p| p.id.is_some_and(repeatable))
            && let Some((index, offer)) = menu.iter().enumerate().find(|(_, o)| {
                o.kind == "ability"
                    && o.direct_ability()
                        .is_some_and(|a| a.program_search_fee().is_some())
            })
            && let Some(id) = self.remaining_stack().and_then(|cards| {
                cards
                    .into_iter()
                    .find(|&(id, n)| n > 0 && repeatable(id))
                    .map(|p| p.0)
            })
            && self.credits >= cost(offer) + i64::from(id.card().cost.unwrap_or_default())
        {
            return Some(index);
        }
        // The setup click already paid for the installation. If a program
        // must leave, prefer a redundant search to a live source of income.
        let release = || {
            menu.iter().enumerate().filter(|(_, a)| {
                a.kind == "select"
                    && a.pick_purpose == Some("replace")
                    && a.id.is_some_and(|id| id.card().kind == Kind::Program)
            })
        };
        if self
            .view
            .focus
            .as_ref()
            .and_then(|p| p.id)
            .is_some_and(economy::loaded_income)
        {
            // The same review can stay open after enough memory has been
            // freed. Accept the installation before considering more losses.
            if let Some(i) = menu.iter().position(|o| {
                o.pick_purpose == Some("replace") && o.mode.as_deref() == Some("decline")
            }) {
                return Some(i);
            }
            if let Some((i, _)) = release().find(|(_, a)| {
                a.card
                    .as_deref()
                    .is_some_and(|uid| self.replaceable_program(uid))
            }) {
                return Some(i);
            }
        }
        if self
            .view
            .focus
            .as_ref()
            .and_then(printed)
            .is_some_and(|p| p.kind == Kind::Program)
            && release().any(|(_, o)| o.id.is_some_and(repeatable))
        {
            return release()
                .find(|(_, o)| rules(*o).and_then(Definition::program_search_fee).is_some())
                .map(|(i, _)| i);
        }
        if focus.is_some_and(|d| {
            matches!(
                d.play,
                [Effect::ToGrip(
                    trace7_rules::cards::selection::ToGrip::Heap { .. }
                )]
            )
        }) {
            return menu.iter().position(|o| {
                o.kind == "select" && o.id.is_some_and(|id| id.card().has_subtype("virus"))
            });
        }
        if focus.is_some_and(temporary) {
            let heap = self
                .view
                .runner
                .discard
                .iter()
                .any(|p| p.id.is_some_and(repeatable));
            if let Some(i) = menu
                .iter()
                .position(|a| a.mode.as_deref() == Some(if heap { "heap" } else { "stack" }))
            {
                return Some(i);
            }
        }
        if focus.is_some_and(reinstall) {
            if let Some(i) = menu.iter().position(|o| {
                o.kind == "select"
                    && o.card
                        .as_ref()
                        .is_some_and(|uid| self.rig().any(|p| p.uid == *uid && recycle(p)))
            }) {
                return Some(i);
            }
            if let Some(p) = self.trade_for_coverage(self.credits)
                && let Some(i) = menu
                    .iter()
                    .position(|o| o.kind == "select" && o.card.as_ref() == Some(&p.uid))
            {
                return Some(i);
            }
            // The first selection paid the sacrifice. Re-evaluate the
            // actual legal menu with the retired program gone.
            if let Some((i, _)) = menu
                .iter()
                .enumerate()
                .filter(|(_, o)| o.kind == "select" && !o.play_warning)
                .filter_map(|(i, o)| {
                    let id = o.id?;
                    let rebate = i64::from(id.card().cost.unwrap_or_default()) - cost(o);
                    Some((i, self.recovered_coverage(id, None, self.credits + rebate)?))
                })
                .max_by_key(|(_, value)| *value)
            {
                return Some(i);
            }
            if let Some(i) = menu.iter().position(|o| {
                o.kind == "select"
                    && rules(o)
                        .and_then(|d| d.breaker)
                        .is_some_and(|b| matches!(b.payment, BreakPayment::Power(_)))
            }) {
                return Some(i);
            }
        }
        if focus.is_some_and(|d| temporary(d) || reinstall(d) || d.program_search_fee().is_some()) {
            return menu
                .iter()
                .position(|o| o.kind == "select" && o.id.is_some_and(repeatable));
        }
        // Optional install during another install. An offered program can
        // be legal via replacement yet still cost more than the saved click.
        if self.view.phase == "choice"
            && !self.view.active.is_corp()
            && self.view.runner.active_identity.is_some_and(|id| {
                self.rig().filter_map(|p| p.id).any(|p| {
                    trace7_rules::cards::effects_on(
                        id,
                        trace7_rules::cards::Event::FirstRunnerInstall,
                        None,
                        Some(p),
                    )
                    .any(|e| {
                        matches!(
                            e,
                            Effect::Runner(RunnerEffect::DiscountInstall {
                                cards: trace7_rules::cards::selection::GripInstall::SameType(_),
                                ..
                            })
                        )
                    })
                })
            })
            && menu.iter().any(|a| a.mode.as_deref() == Some("decline"))
        {
            // Compare the actual legal tools, rather than accepting the first
            // slot in the grip. Ties keep the visible offer order.
            return menu
                .iter()
                .enumerate()
                .rev()
                .filter_map(|(i, o)| {
                    if o.pick_purpose != Some("install") || o.kind != "select" || o.play_warning {
                        return None;
                    }
                    let face = printed(o)?;
                    if face.kind != Kind::Program
                        || i64::from(face.memory.unwrap_or_default()) + self.view.runner.memory
                            > self.view.runner.max_memory
                    {
                        return None;
                    }
                    Some((i, self.runner_play(o, face, rules(o)?)))
                })
                .max_by_key(|&(_, score)| score)
                .map(|(i, _)| i);
        }
        None
    }

    pub(super) fn develop_engine(&self) -> Option<usize> {
        let menu = &self.view.offers;
        let plays = || {
            menu.iter().enumerate().filter(|(_, a)| {
                a.kind == "play" && !a.secondary && !a.early_answer && !a.play_warning
            })
        };
        if let Some(mill) = menu.iter().position(|a| {
            a.kind == "ability"
                && a.direct_ability()
                    .is_some_and(|a| matches!(a.effects(), [Effect::TrashTopRd]))
        }) {
            if self.view.corp.deck <= self.clicks {
                return Some(mill);
            }
            if let Some((i, _)) = plays().find(|(_, a)| {
                rules(*a).is_some_and(|d| {
                    d.modifiers
                        .iter()
                        .any(|m| matches!(m, Modifier::ResourceTrashCredits(_)))
                })
            }) {
                return Some(i);
            }
        }
        let keep = plays()
            .find(|(_, a)| rules(*a).is_some_and(reinstall))
            .map(|(i, _)| i);
        if let Some(slot) = keep
            && (self.rig().any(recycle)
                || self
                    .trade_for_coverage(self.credits - cost(&menu[slot]))
                    .is_some())
        {
            return keep;
        }
        if self.clicks >= 2
            && (self.clicks >= 4 || keep.is_some())
            && !self.rig().any(|p| p.id.is_some_and(repeatable))
            && let Some((i, _)) = plays().find(|(_, o)| rules(*o).is_some_and(temporary))
            && (self
                .view
                .runner
                .discard
                .iter()
                .any(|p| p.id.is_some_and(repeatable))
                || self
                    .remaining_stack()
                    .is_some_and(|cards| cards.iter().any(|(&id, &n)| n > 0 && repeatable(id))))
        {
            return Some(i);
        }
        if self.clicks >= 2
            && self.view.runner.deck > self.view.runner.limit
            && self.hand.len() < self.view.runner.limit as usize
            && let Some((i, _)) = plays().find(|(_, o)| {
                rules(*o).is_some_and(|d| {
                    d.abilities.iter().any(|a| {
                        Self::income_draw(a, 0)
                            .is_some_and(|p| p.draw > 0 && p.credits > 0 && p.clicks == 1)
                    })
                }) && o.id.is_some_and(|id| !self.installed(&id.card().id))
            })
        {
            return Some(i);
        }
        None
    }
}

impl Seat<'_> {
    pub(super) fn first_subtype(&self, ice: &Seen, class: Class) -> bool {
        !self.view.runner.encountered
            && self
                .view
                .runner
                .active_identity
                .and_then(definition)
                .is_some_and(|d| {
                    d.modifiers
                        .contains(&Modifier::FirstEncounterSubtype(class))
                })
            && self.view.servers.iter().any(|site| {
                site.ice
                    .iter()
                    .rev()
                    .find(|p| p.rezzed || p.uid == ice.uid)
                    .is_some_and(|p| p.uid == ice.uid)
            })
    }

    pub(super) fn extra_break_price(&self) -> Option<i64> {
        self.rig()
            .filter(|p| !p.suppressed)
            .filter_map(|p| p.id)
            .flat_map(|id| {
                trace7_rules::cards::effects(id, trace7_rules::cards::Event::PartialBreak)
            })
            .filter_map(|e| match e {
                Effect::OfferExtraBreak(n) => Some(i64::from(n)),
                _ => None,
            })
            .min()
    }
}

impl Seat<'_> {
    /// A discard to break one row is not damage protection if that row
    /// would have dealt one damage and the Corp still has a paid hit.
    pub(super) fn exhausts_grip(&self, site: &Server, budget: i64, grip: i64) -> bool {
        let finishing_hit = self.view.corp.scored.iter().any(|card| {
            !card.suppressed
                && rules(card).is_some_and(|d| {
                    d.abilities.iter().enumerate().any(|(i, a)| {
                        matches!(a.cost,Cost::Agenda(n) if i64::from(n)<=card.counters.agenda)
                            && card.used.get(i) != Some(&true)
                            && matches!(a.effects(), [Effect::Damage(_, 1..)])
                    })
                })
        });
        if !finishing_hit {
            return false;
        }
        let damage_rows = |id| {
            let (grant, row) = definition(id)?.encounter_grant()?;
            let amount = grant.count(Some(grip.max(0) as usize), None)?;
            let hit = trace7_rules::observation::Row::projected(id, row);
            hit.effect.damage.is_some().then_some(amount)
        };
        for layer in site.ice.iter().filter(|p| !p.suppressed) {
            let stranded = |id: PrintId, rows| {
                let possible = horizon::possible_layer(layer, id, &site.id);
                let Some(strength) = possible.strength else {
                    return false;
                };
                !self.rig().any(|piece| {
                    self.break_cost_with_grip(
                        piece,
                        &possible,
                        strength,
                        rows,
                        EarlierBreaks::default(),
                        grip,
                    )
                    .is_some_and(|price| {
                        price.grip < grip
                            && price.credits <= budget
                            && price.power <= piece.counters.power
                            && price.virus <= piece.counters.virus
                    })
                })
            };
            if let Some(id) = layer.print() {
                if damage_rows(id).is_some_and(|rows| stranded(id, rows)) {
                    return true;
                }
            } else if self.opponent.is_some_and(|list| {
                list.keys().copied().any(|id| {
                    self.memory.knowledge.copies(Some(list), id) > 0
                        && i64::from(id.card().cost.unwrap_or_default()) <= self.view.corp.credits
                        && damage_rows(id).is_some_and(|rows| stranded(id, rows))
                })
            }) {
                return true;
            }
        }
        false
    }
}

fn reserve(d: &Definition) -> Option<(u8, i16)> {
    d.abilities
        .iter()
        .find_map(|a| match (a.cost, a.effects()) {
            (
                Cost::TrashAndPay(0),
                [
                    Effect::Runner(RunnerEffect::ReserveTop {
                        count, discount, ..
                    }),
                ],
            ) => Some((*count, *discount)),
            _ => None,
        })
}

impl Seat<'_> {
    /// Only one overflow card is likely to find a use before discard.
    /// The final click has no such outlet. Other scheduled draws use
    /// both stack capacity and the turn limit.
    pub(super) fn useful_draws(&self, n: i64, grip: i64, clicks: i64, scheduled: i64) -> i64 {
        let r = &self.view.runner;
        let room = r.limit - grip;
        // If playing the event made the only slot, deploy another
        // card first. Do not fill the grip merely to discard again.
        n.min(r.deck.min(r.draw_limit.map_or(r.deck, |n| n as i64)) - scheduled)
            .min(room + i64::from(room >= 2 && clicks > 0))
            .max(0)
    }

    fn refill_mode(&self, d: &Definition, playing: bool) -> Option<(&'static str, i64)> {
        let (tags, n) = d.clear_or_draw()?;
        if self.event_clears_threat(tags) {
            return Some(("remove-tags", 116));
        }
        let removed = self.view.runner.tags.min(tags);
        let spent = i64::from(playing);
        // The draw-only branch spends a card and a click. Wait until
        // it fills more real slots than a basic draw, so an installed
        // tool gets to attack before another round of setup.
        let cards = self.useful_draws(n, self.hand.len() as i64 - spent, 0, 0);
        let draw = match cards {
            0..=2 => 0,
            _ => 92 + 3 * cards,
        };
        let clear = if removed > 0 {
            self.tag_priority() + 12 * removed
        } else {
            0
        };
        Some(if clear > draw {
            ("remove-tags", clear)
        } else {
            ("draw", draw)
        })
    }

    pub(super) fn refill_answer(&self) -> Option<usize> {
        let v = self.view;
        if v.phase != "choice" || v.heist.is_some() {
            return None;
        }
        let d = rules(v.focus.as_ref()?)?;
        let (mode, _) = self.refill_mode(d, false)?;
        v.offers
            .iter()
            .position(|a| a.mode.as_deref() == Some(mode))
            .or_else(|| {
                v.offers
                    .iter()
                    .enumerate()
                    .filter_map(|(i, a)| Some((i, a.amount?)))
                    .max_by_key(|&(_, n)| n)
                    .map(|(i, _)| i)
            })
    }

    pub(super) fn extend_turn(&self, a: &Offer, d: &Definition) -> Option<i64> {
        if let Some((_, value)) = self.refill_mode(d, true) {
            return Some(value - 5 * cost(a));
        }
        use trace7_rules::cards::behavior::Damage;
        let ([Effect::GainClicks(n)], [Effect::DamageCost(Damage::Core, damage)]) =
            (d.play, d.pay_extra)
        else {
            return None;
        };
        let r = &self.view.runner;
        let gain = i64::from(*n) - a.click_cost.max(1);
        let limit = r.limit - i64::from(*damage);
        let grip = self.hand.len() as i64 - 1 - i64::from(*damage);
        if gain <= 0
            || limit < 3
            || grip < 0
            || self.response_risk(limit, self.credits - cost(a), self.steal_threat())
        {
            return Some(0);
        }
        let trigger = self.first_core_reward();
        if trigger > 0 {
            return Some(88 + 6 * trigger);
        }
        // With no damage payoff, buy time only near the end of the
        // turn, to replenish a depleted bank or open a second attack.
        let need = self.credits < self.money_goal() || near_win(&self.view.corp, 2);
        Some(
            if gain >= 2 && need && self.clicks <= 2 && limit >= 4 && grip >= 2 {
                84
            } else {
                0
            },
        )
    }

    /// Compare actual discounted equipment with installing it directly.
    /// Use the same price on the ensuing installation menu.
    fn discounted_install(
        &self,
        id: PrintId,
        discount: i16,
        fee: i64,
        charge: bool,
    ) -> Option<i64> {
        let c = id.card();
        let r = &self.view.runner;
        if self.installed(&c.id)
            || i64::from(c.memory.unwrap_or_default()) > (r.max_memory - r.memory).max(0)
            || c.has_subtype("console")
                && self
                    .rig()
                    .any(|p| printed(p).is_some_and(|p| p.has_subtype("console")))
        {
            return None;
        }
        let rebate = if c.kind == Kind::Program {
            self.program_discount(true)
        } else {
            0
        };
        let full = (i64::from(c.cost?) - rebate).max(0);
        let price = (full - i64::from(discount)).max(0) + fee;
        if price > self.credits {
            return None;
        }
        let play = Offer {
            kind: "play",
            id: Some(id),
            credit_cost: price,
            ..Default::default()
        };
        let tool = definition(id)?;
        let score = self.runner_play(&play, c, tool);
        let charged = charge && tool.install_power().is_some_and(|n| n > 0);
        // An event consumes another grip card. Only buy a useful
        // installation, and prefer the event when it saves real money.
        Some(if score > 0 {
            score + 6 * (full - price + i64::from(charged)) - 4
        } else {
            score
        })
    }

    pub(crate) fn open_reserve(&self, action: &Offer) -> bool {
        action.direct_ability().is_some_and(|a| {
            matches!(a.cost, Cost::TrashAndPay(0))
                && matches!(
                    a.effects(),
                    [Effect::Runner(RunnerEffect::ReserveTop { .. })]
                )
        }) && rules(action)
            .and_then(|d| self.stack_install_value(d, 0))
            .is_some_and(|s| s > 0)
    }

    /// Estimate a discounted install from the remaining registration.
    /// Require at least one affordable fresh tool in expectation.
    pub(super) fn stack_install_value(&self, d: &Definition, cost: i64) -> Option<i64> {
        if let [Effect::Runner(RunnerEffect::InstallEquipment { discount, charge })] = d.play {
            return Some(
                self.hand
                    .iter()
                    .filter_map(|p| p.id)
                    .filter(|id| matches!(id.card().kind, Kind::Hardware | Kind::Program))
                    .filter_map(|id| self.discounted_install(id, *discount, cost, *charge))
                    .max()
                    .unwrap_or(0),
            );
        }
        if let Some((count, discount)) = reserve(d) {
            let size = self.view.runner.deck;
            if size <= 0 {
                return Some(0);
            }
            let outs: i64 = self
                .remaining_stack()?
                .into_iter()
                .filter(|(id, _)| {
                    let c = id.card();
                    (c.kind == Kind::Program
                        || c.kind == Kind::Resource && c.has_subtype("virtual"))
                        && self
                            .discounted_install(*id, discount, cost, false)
                            .is_some_and(|score| score >= 50)
                })
                .map(|(_, n)| i64::from(n))
                .sum();
            return Some(if outs * i64::from(count) >= size {
                102
            } else {
                0
            });
        }
        self.opponent?;
        let [Effect::TrashStackAndInstall { count, discount }] = d.play else {
            return None;
        };
        if self.view.runner.deck <= 0 {
            return None;
        }
        // A rezzed heap lock prevents the subsequent installation.
        if self.view.servers.iter().flat_map(|s| &s.root).any(|p| {
            p.rezzed
                && !p.suppressed
                && rules(p).is_some_and(|d| d.modifiers.contains(&Modifier::LockHeap))
        }) {
            return Some(0);
        }
        let n = i64::from(*count);
        let wallet = self.credits - cost + i64::from(*discount);
        let outs: i64 = self
            .remaining_stack()?
            .into_iter()
            .filter(|(id, _)| {
                let c = id.card();
                matches!(c.kind, Kind::Hardware | Kind::Resource | Kind::Program)
                    && i64::from(c.cost.unwrap_or_default()) <= wallet
                    && !self.installed(&c.id)
            })
            .map(|(_, n)| i64::from(n))
            .sum();
        Some(if n * outs >= self.view.runner.deck {
            102
        } else {
            0
        })
    }

    /// Once the top cards have been revealed only the live installation
    /// offers compete. Use the same valuation at the discounted price.
    fn stack_install_choice(&self, d: &Definition) -> Option<usize> {
        let menu = &self.view.offers;
        let (discount, charge) = match d.play {
            [Effect::TrashStackAndInstall { discount, .. }] => (*discount, false),
            [Effect::Runner(RunnerEffect::InstallEquipment { discount, charge })] => {
                (*discount, *charge)
            }
            _ => {
                let (_, discount) = reserve(d)?;
                // The second menu returns reserved cards to the stack.
                // Protect the same tools we would keep on a grip discard.
                if menu
                    .iter()
                    .all(|a| a.kind == "select" && a.pick_purpose == Some("recover"))
                {
                    return menu
                        .iter()
                        .enumerate()
                        .filter(|(_, a)| !a.unselect)
                        .min_by_key(|(_, a)| self.discard_from_grip(a))
                        .map(|(i, _)| i);
                }
                (discount, false)
            }
        };
        if !menu
            .iter()
            .any(|a| a.kind == "select" && a.pick_purpose == Some("install"))
        {
            return None;
        }
        menu.iter()
            .enumerate()
            .rev()
            .filter_map(|(i, a)| {
                if a.mode.as_deref() == Some("decline") {
                    return Some((i, 1));
                }
                if a.kind != "select" || a.pick_purpose != Some("install") || a.play_warning {
                    return None;
                }
                let id = a.id?;
                let score = self
                    .discounted_install(id, discount, 0, charge)
                    .unwrap_or_default();
                Some((i, score))
            })
            .max_by_key(|(_, score)| *score)
            .map(|(i, _)| i)
    }
}
