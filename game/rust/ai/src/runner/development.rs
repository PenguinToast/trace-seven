//! Plan a new installation before a temporary program returns to the
//! stack or after an installed breaker runs out of counters.
use super::*;

pub(super) fn repeatable(id: PrintId) -> bool {
    crate::income::repeatable_rate(id) > 1
}

fn recycle(card: &Seen) -> bool {
    card.returns_to_stack
        || card.expires_after_discard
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

#[derive(Clone, Copy)]
enum Temporary {
    EitherPile,
    Stack(i16),
}

impl Temporary {
    fn from_effects(effects: &[Effect]) -> Option<Self> {
        use trace7_rules::cards::selection::StackChoice;
        match effects {
            [Effect::Runner(RunnerEffect::SearchTemporaryProgram)] => Some(Self::EitherPile),
            [
                Effect::Runner(RunnerEffect::SearchStack(StackChoice::TemporaryProgram(discount))),
            ] => Some(Self::Stack(*discount)),
            _ => None,
        }
    }

    fn offer(a: &Offer) -> Option<Self> {
        if a.early_answer || a.play_warning || a.secondary {
            return None;
        }
        match a.kind {
            "play" => Self::from_effects(rules(a)?.play),
            "ability" | "runner-ability" => Self::from_effects(a.direct_ability()?.effects()),
            _ => None,
        }
    }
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

    /// A temporary install can be kept by retiring it for its own
    /// printed rebate. Check capacity and the remaining passage budget.
    fn temporary_coverage(&self, id: PrintId, bank: i64) -> Option<(i64, i64)> {
        if id.card().kind != Kind::Program {
            return None;
        }
        self.recovered_coverage(
            id,
            None,
            bank + i64::from(id.card().cost.unwrap_or_default()),
        )
    }

    /// A stack-only search excludes viruses and pays for the program.
    /// The free temporary event can also reach the heap. Use the same
    /// ranking before activation and once the legal targets are shown.
    fn temporary_target(
        &self,
        search: Temporary,
        id: PrintId,
        bank: i64,
    ) -> Option<(bool, (i64, i64))> {
        let card = id.card();
        let r = &self.view.runner;
        if card.kind != Kind::Program
            || self.installed(id.name())
            || i64::from(card.memory.unwrap_or_default()) + r.memory > r.max_memory
        {
            return None;
        }
        let fee = match search {
            Temporary::Stack(_) if card.has_subtype("virus") => return None,
            Temporary::Stack(discount) => {
                (i64::from(card.cost?) - i64::from(discount) - self.program_discount(true)).max(0)
            }
            Temporary::EitherPile => 0,
        };
        if bank < fee {
            return None;
        }
        if repeatable(id) && !self.rig().any(|p| p.id.is_some_and(repeatable)) {
            // Never buy a second temporary copy and spend a reinstall
            // when the first copy can be installed permanently.
            if matches!(search, Temporary::Stack(_)) && self.hand.iter().any(|p| p.id == Some(id)) {
                return None;
            }
            return Some((true, (0, -fee)));
        }
        let (width, price) = self.temporary_coverage(id, bank - fee)?;
        Some((false, (width, price - fee)))
    }

    fn temporary_source(
        &self,
        search: Temporary,
        bank: i64,
    ) -> Option<(bool, &'static str, PrintId, i64)> {
        self.view
            .runner
            .discard
            .iter()
            .filter(|_| matches!(search, Temporary::EitherPile))
            .filter_map(|p| Some((p.id?, true)))
            .chain(
                self.remaining_stack()
                    .unwrap_or_default()
                    .into_iter()
                    .filter_map(|(id, n)| (n > 0).then_some((id, false))),
            )
            .filter_map(|(id, heap)| Some((self.temporary_target(search, id, bank)?, heap, id)))
            .max()
            .map(|((income, (_, price)), heap, id)| {
                (income, if heap { "heap" } else { "stack" }, id, -price)
            })
    }

    /// Clicks before a purchase out-earns taking ordinary credits.
    /// Count a reinstall as another setup click for a temporary tool.
    pub(super) fn income_payback(&self, a: &Offer) -> Option<i64> {
        let id = a.id?;
        let (id, price, clicks) = if a.kind == "play" && repeatable(id) {
            (id, cost(a), a.click_cost.max(1))
        } else if let Some(search) = Temporary::offer(a) {
            let (true, _, target, install) =
                self.temporary_source(search, self.credits - cost(a))?
            else {
                return None;
            };
            (target, cost(a) + install, a.click_cost.max(1) + 1)
        } else if rules(a)?.program_search_fee().is_some() {
            let (source, target, fee) = self.income_target()?;
            if source != id {
                return None;
            }
            (target, fee, i64::from(a.kind == "play"))
        } else {
            return None;
        };
        let extra = crate::income::repeatable_rate(id) - 1;
        (extra > 0).then(|| clicks + (price + clicks) / extra + 1)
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

    /// The trigger presents its legal grip installs and decline together.
    /// A saved click is valuable only if the remaining run is still funded.
    fn run_install(&self) -> Option<usize> {
        use trace7_rules::cards::{Event, effects, selection::GripInstall};
        let v = self.view;
        let run = v.run.as_ref()?;
        let focus = v.focus.as_ref()?;
        let source = focus.id?;
        let discount = [Event::RunStarted, Event::FirstIcePassed]
            .into_iter()
            .flat_map(|e| effects(source, e))
            .find_map(|e| match e {
                Effect::Runner(RunnerEffect::DiscountInstall {
                    cards: GripInstall::Icebreaker | GripInstall::Hardware,
                    amount,
                    ..
                }) => Some(amount),
                _ => None,
            })?;
        let site = self.server(&run.server);
        let mut best = (
            0,
            v.offers
                .iter()
                .position(|o| o.mode.as_deref() == Some("decline"))?,
        );
        let tax = self.steal_taxes(site);
        let known = self.known_root_agenda(site).or_else(|| {
            if site.id != "rd" {
                return None;
            }
            let id = self.memory.knowledge.top()?;
            (id.card().kind == Kind::Agenda).then_some((id, 0))
        });
        let reserve = known
            .and_then(|goal| self.return_steal(site, goal, prizes::SiteTax::active(site)))
            .unwrap_or(planning::Spend {
                credits: tax.pool,
                cards: tax.grip,
                clicks: tax.clicks,
            });
        for (i, o) in v.offers.iter().enumerate() {
            if o.pick_purpose != Some("install")
                || o.play_warning
                || !self.hand.iter().any(|p| Some(&p.uid) == o.card.as_ref())
            {
                continue;
            }
            let Some(id) = o.id else { continue };
            let Some((score, price)) = self.discounted_quote(id, discount, 0, false) else {
                continue;
            };
            let card = id.card();
            let mut grip = self.hand.len() as i64 - 1;
            let damage: i64 = effects(id, Event::Installed)
                .filter_map(|e| match e {
                    Effect::Damage(_, n) => Some(i64::from(n)),
                    _ => None,
                })
                .sum();
            grip -= damage;
            if grip < 0 {
                continue;
            }
            // Count the first hardware draw only while its limit is unused.
            let draw = if card.kind == Kind::Hardware && !focus.used.iter().any(|n| *n) {
                effects(source, Event::FirstHardwareInstalled)
                    .filter_map(|e| match e {
                        Effect::Draw(n) => Some(i64::from(n)),
                        _ => None,
                    })
                    .sum::<i64>()
                    .min(v.runner.deck)
                    .min(v.runner.draw_limit.map_or(v.runner.deck, |n| n as i64))
            } else {
                0
            };
            grip += draw;
            let mut passage = 0;
            let mut opens = false;
            for ice in site.ice.iter().take(run.ice_ahead).filter(|p| p.rezzed) {
                let old = self.row_price(ice);
                let new = self.installed_passage(id, ice, site, None);
                opens |= old.is_none() && new.is_some();
                passage += old.into_iter().chain(new).min().unwrap_or_default();
            }
            let budget = self.success_budget(grip)?;
            let spent = price + passage;
            if spent > self.credits + run.credits
                || spent + reserve.credits > budget.funds.cash + budget.funds.temporary
                || budget.funds.cards < reserve.cards.max(self.known_access_damage(site))
                || self.ambush_shortfall(site, budget.funds.cards)
                || self.net_exposed(grip + self.basic_cards(self.clicks), true)
            {
                continue;
            }
            let value = score + 12 * draw + if opens { 100 } else { 0 };
            if value > best.0 {
                best = (value, i);
            }
        }
        Some(best.1)
    }

    /// A start-of-turn storage prompt can omit the focus. Match the
    /// offered physical copy to its host instead of guessing the source.
    fn held_install(&self) -> Option<usize> {
        if self.view.run.is_some() {
            return None;
        }
        self.view
            .offers
            .iter()
            .enumerate()
            .rev()
            .filter(|(_, o)| o.pick_purpose == Some("install") && !o.play_warning)
            .filter_map(|(i, o)| {
                let host = self
                    .rig()
                    .find(|p| p.held.iter().any(|q| Some(&q.uid) == o.card.as_ref()))?;
                let discount =
                    trace7_rules::cards::effects(host.id?, trace7_rules::cards::Event::TurnStarted)
                        .find_map(|e| match e {
                            Effect::Runner(RunnerEffect::OfferHeldInstall(n)) => Some(n),
                            _ => None,
                        })?;
                let score = self.discounted_install(o.id?, discount, 0, false)?;
                (score > 0).then_some((i, score))
            })
            .max_by_key(|(_, score)| *score)
            .map(|(i, _)| i)
    }

    pub(super) fn rig_decision(&self) -> Option<usize> {
        let menu = &self.view.offers;
        let focus = self.view.focus.as_ref().and_then(rules);
        // The draw filter offers only the newly drawn grip cards.
        if self.view.phase == "choice"
            && focus.is_some_and(|d| d.abilities.iter().any(draw_priority::filters_draw))
            && menu.iter().all(|a| {
                a.card_pick
                    && a.pick_purpose.is_none()
                    && self.hand.iter().any(|p| Some(&p.uid) == a.card.as_ref())
            })
        {
            return menu
                .iter()
                .enumerate()
                .max_by_key(|(_, a)| self.discard_from_grip(a))
                .map(|(i, _)| i);
        }
        if self.view.phase == "choice"
            && let Some(i) = self
                .run_install()
                .or_else(|| self.held_install())
                .or_else(|| self.pick_recovered())
        {
            return Some(i);
        }
        if self.view.phase == "choice"
            && let Some((i, _)) = focus.and_then(|d| self.via_discount(d, None))
        {
            return Some(i);
        }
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
        if self.view.phase == "response"
            && let Some(i) = self.funded_tutor()
        {
            return Some(i);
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
            // Both cards stay in the heap until the pair is committed.
            // On the second menu only the first physical pick is absent.
            let first = self
                .view
                .runner
                .discard
                .iter()
                .filter(|p| p.id.is_some_and(|id| id.card().has_subtype("virus")))
                .find(|p| !menu.iter().any(|a| a.card.as_ref() == Some(&p.uid)))
                .and_then(|p| p.id);
            return menu
                .iter()
                .enumerate()
                .rev()
                .filter(|(_, a)| a.kind == "select")
                .filter_map(|(i, a)| {
                    let id = a.id.filter(|id| id.card().has_subtype("virus"))?;
                    let bid = self.virus_recovery(id, self.credits).unwrap_or(0);
                    Some((i, (Some(id) != first, bid)))
                })
                .max_by_key(|(_, score)| *score)
                .map(|(i, _)| i);
        }
        if let Some(source) = self
            .view
            .focus
            .as_ref()
            .and_then(|f| f.id)
            .filter(|id| investment::stages_install(*id))
            && let Some((i, _)) = menu
                .iter()
                .enumerate()
                .filter(|(_, a)| {
                    a.kind == "select"
                        && a.id.is_some_and(|child| self.can_stage(source, child))
                        && self.hand.iter().any(|p| Some(&p.uid) == a.card.as_ref())
                })
                .min_by_key(|(_, a)| self.discard_from_grip(a))
        {
            return Some(i);
        }
        let search = menu
            .iter()
            .find_map(|o| match o.question? {
                trace7_rules::cards::TurnQuestion::Instruction(e) => Temporary::from_effects(&[e]),
                _ => None,
            })
            .or_else(|| focus.and_then(|d| Temporary::from_effects(d.play)));
        if let Some(search) = search {
            if menu
                .iter()
                .any(|o| matches!(o.mode.as_deref(), Some("heap" | "stack")))
            {
                let (_, source, ..) = self.temporary_source(search, self.credits)?;
                return menu.iter().position(|o| o.mode.as_deref() == Some(source));
            }
            if let Some((i, _)) = menu
                .iter()
                .enumerate()
                .rev()
                .filter(|(_, o)| {
                    o.kind == "select" && o.pick_purpose == Some("install") && !o.play_warning
                })
                .filter_map(|(i, o)| Some((i, self.temporary_target(search, o.id?, self.credits)?)))
                .max_by_key(|(_, rank)| *rank)
            {
                return Some(i);
            }
        }
        if focus.is_some_and(reinstall) {
            if let Some(i) = menu.iter().position(|o| {
                o.kind == "select"
                    && o.card.as_ref().is_some_and(|uid| {
                        self.rig()
                            .any(|p| p.uid == *uid && self.replay_sacrifice(p))
                    })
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
        if focus.is_some_and(|d| reinstall(d) || d.program_search_fee().is_some()) {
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

    /// Some registrations use two routes to the same long-term source
    /// of cash. Seek it in the opening grip, including a temporary
    /// installation the deck can keep or draw back next turn.
    pub(crate) fn redraw_for_income(&self) -> Option<bool> {
        if self.level != ARCHITECT || !self.practice || self.view.heist.is_some() {
            return None;
        }
        let list = self.own?;
        let registered = || list.iter().filter_map(|(&id, &n)| (n > 0).then_some(id));
        let search =
            |d: &Definition| matches!(Temporary::from_effects(d.play), Some(Temporary::EitherPile));
        if !registered().any(|id| id.card().kind == Kind::Program && repeatable(id))
            || !registered().filter_map(definition).any(search)
            || !registered().filter_map(definition).any(reinstall)
        {
            return None;
        }
        Some(!self.hand.iter().any(|p| {
            p.id.is_some_and(repeatable)
                || rules(p).is_some_and(|d| {
                    search(d)
                        || d.program_search_fee().is_some()
                        || d.abilities
                            .iter()
                            .any(|a| !a.once && Self::income_draw(a, 0).is_some())
                })
        }))
    }

    /// A paid ability may be offered alongside basic actions without
    /// any separate response window. Commit the same funded purchase
    /// there, after considering immediate wins and urgent defense.
    fn funded_tutor(&self) -> Option<usize> {
        self.view
            .offers
            .iter()
            .position(|a| self.funded_tutor_target(a).is_some())
    }

    /// Keep the search bound to the funded target across its picker.
    /// An independent generic install rank can prefer an access tool
    /// over the income engine we spent the tutor to find.
    pub(crate) fn funded_tutor_target(&self, a: &Offer) -> Option<PrintId> {
        if self.clicks <= 0
            || self.view.active.is_corp()
            || self.view.run.is_some()
            || a.kind != "ability"
            || a.play_warning
        {
            return None;
        }
        a.direct_ability()?.program_search_fee()?;
        if let Some((source, target, fee)) = self.income_target()
            && Some(source) == a.id
            && self.credits >= fee
        {
            return Some(target);
        }
        self.pressure_tutor_target(a)
    }

    /// Find a missing program that grows accesses on a reachable pile.
    /// Spending the flexible tutor makes sense if we can collect the
    /// extra card before a purge and still afford an unseen agenda.
    pub(super) fn pressure_tutor_target(&self, a: &Offer) -> Option<PrintId> {
        use trace7_rules::cards::Event;
        if self.level != ARCHITECT
            || !self.practice
            || self.view.run.is_some()
            || self.view.mission.is_some()
            || self.view.heist.is_some()
        {
            return None;
        }
        let install = a.kind == "play";
        let setup = i64::from(install);
        let fee = i64::from(rules(a)?.program_search_fee()?) + if install { cost(a) } else { 0 };
        if self.clicks < setup + 2 || fee > self.credits {
            return None;
        }
        let space = self.view.runner.max_memory - self.view.runner.memory
            + if install {
                0
            } else {
                printed(a)?.memory.map_or(0, i64::from)
            };
        let opponent = self.opponent?;
        let cards = self.remaining_stack()?;
        for (name, event, size) in [
            ("rd", Event::RdAccessCount, self.view.corp.deck),
            ("hq", Event::HqAccessCount, self.view.corp.hand_size as i64),
        ] {
            let grows = |id| {
                central::grows_access(id, event)
                    || name == "rd"
                        && definition(id).is_some_and(|d| {
                            d.ai.iter().any(|h| {
                                matches!(
                                    h,
                                    Hint::Setup(trace7_rules::cards::ai::Setup::GrowingAccess)
                                )
                            })
                        })
            };
            if size <= 1 + self.breach_bonus(name, false)
                || self
                    .rig()
                    .chain(self.hand.iter())
                    .filter_map(Seen::print)
                    .any(grows)
            {
                continue;
            }
            let site = self.server(name);
            for (&id, &count) in &cards {
                if count == 0
                    || id.card().kind != Kind::Program
                    || !grows(id)
                    || i64::from(id.card().memory.unwrap_or_default()) > space
                {
                    continue;
                }
                let retired = self.rig().find(|p| Some(&p.uid) == a.card.as_ref());
                let previous =
                    install.then(|| printed(a).and_then(|c| c.cost).map_or(0, i64::from));
                let (price, _) = self.program_install_price(id, 0, retired, previous)?;
                let Some((money, clicks, grip)) =
                    self.repeated_access_bank(site, fee + price, setup)
                else {
                    continue;
                };
                if opponent.keys().any(|&p| {
                    self.memory.knowledge.copies(Some(opponent), p) > 0
                        && self
                            .future_steal(site, p)
                            .is_some_and(|(c, t, g)| c <= money && t <= clicks && g <= grip)
                }) {
                    return Some(id);
                }
            }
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
        if let Some(i) = self.funded_tutor() {
            return Some(i);
        }
        let keep = plays()
            .find(|(_, a)| rules(*a).is_some_and(reinstall))
            .map(|(i, _)| i);
        if let Some(slot) = keep
            && (self.rig().any(|p| self.replay_sacrifice(p))
                || self
                    .trade_for_coverage(self.credits - cost(&menu[slot]))
                    .is_some())
        {
            return keep;
        }
        if self.clicks >= 2 && !self.heap_locked() {
            // The reinstall event may be missing from the current menu:
            // its sacrifice first becomes legal after the search.
            let retain = keep.map(|i| cost(&menu[i])).or_else(|| {
                self.hand.iter().find_map(|p| {
                    let id = p.id?;
                    reinstall(definition(id)?)
                        .then(|| i64::from(id.card().cost.unwrap_or_default()))
                })
            });
            // A locked or intercepted heap cannot guarantee a second
            // installation of the temporary program itself.
            let retain = retain.filter(|_| !self.heap_intercepted());
            let mut preparation = None;
            for (i, a) in menu.iter().enumerate() {
                let Some(search) = Temporary::offer(a) else {
                    continue;
                };
                if self.clicks <= a.click_cost.max(1)
                    || retain.is_none()
                        && (matches!(search, Temporary::Stack(_)) || self.clicks < 4)
                {
                    continue;
                }
                let bank = self.credits - cost(a) - retain.unwrap_or_default();
                let Some((income, ..)) = self.temporary_source(search, bank) else {
                    // Compare a short funded line only after looking
                    // for a search we can already execute immediately.
                    let clicks = a.click_cost.max(1) + 1;
                    if retain.is_some() && clicks < self.clicks && preparation.is_none() {
                        for extra in 1..=2 {
                            if self.temporary_source(search, bank + extra).is_some()
                                && let Some((_, first)) = self.earn(planning::Spend {
                                    credits: self.credits + extra,
                                    clicks,
                                    cards: 1 + i64::from(a.kind == "play"),
                                })
                            {
                                preparation = Some(first);
                                break;
                            }
                        }
                    }
                    continue;
                };
                // Paying the installation cost and losing the program
                // permanently is a poor short-term substitute for income.
                if retain.is_some() || income {
                    return Some(i);
                }
            }
            if preparation.is_some() {
                return preparation;
            }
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
    /// The Corp can use funded scored abilities on a fresh run before
    /// the Runner collects success income or draws. Count each copy once.
    pub(super) fn scored_run_hit(&self) -> i64 {
        use trace7_rules::cards::{ability::Requirement, behavior::Damage};
        let hits = self
            .view
            .corp
            .scored
            .iter()
            .filter(|card| !card.suppressed && card.counters.agenda > 0)
            .filter_map(|card| {
                rules(card)?
                    .abilities
                    .iter()
                    .filter_map(|a| {
                        let Cost::Agenda(n) = a.cost else { return None };
                        let [Effect::Damage(Damage::Net, hit)] = a.effects() else {
                            return None;
                        };
                        (i64::from(n) <= card.counters.agenda
                            && matches!(a.requirement, Some(Requirement::OncePerRun)))
                        .then_some(i64::from(*hit))
                    })
                    .max()
            })
            .sum::<i64>();
        (hits - self.net_guard(hits)).max(0)
    }

    /// A discard to break one row is not damage protection if that row
    /// would have dealt one damage and the Corp still has a paid hit.
    pub(super) fn exhausts_grip(&self, site: &Server, budget: i64, grip: i64) -> bool {
        if self.scored_run_hit() == 0 {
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
        self.discounted_quote(id, discount, fee, charge)
            .map(|(score, _)| score)
    }

    fn discounted_quote(
        &self,
        id: PrintId,
        discount: i16,
        fee: i64,
        charge: bool,
    ) -> Option<(i64, i64)> {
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
        let value = if score > 0 {
            score + 6 * (full - price + i64::from(charged)) - 4
        } else {
            score
        };
        Some((value, price))
    }

    /// Buying a concealed host is drawing several cards and keeping one
    /// payable install. Price the best of the sample without looking at
    /// stack order. Exclude other searches to keep the valuation finite.
    pub(super) fn hosted_stack_value(&self, a: &Offer, d: &Definition) -> Option<i64> {
        use trace7_rules::cards::{Event, effects};
        let discount = d.abilities.iter().find_map(|b| b.release_discount())?;
        let count = effects(a.id?, Event::Installed).find_map(|e| match e {
            Effect::Runner(RunnerEffect::HostStack { count }) => Some(count),
            _ => None,
        })?;
        let size = self.view.runner.deck;
        if size == 0 || self.installed(a.id?.name()) {
            return Some(0);
        }
        let mut bids = vec![];
        for (id, copies) in self.remaining_stack()? {
            // The observation quotes only stored programs before release.
            if copies == 0
                || id.card().kind != Kind::Program
                || definition(id)
                    .is_none_or(|child| child.storage.is_some() || reserve(child).is_some())
            {
                continue;
            }
            if let Some(bid) = self
                .discounted_install(id, discount, cost(a), false)
                .filter(|b| *b > 0)
            {
                bids.push((bid, i64::from(copies)));
            }
        }
        bids.sort_unstable();
        let (mut left, mut missed, mut score) = (size, 1., 0.);
        for (bid, n) in bids.into_iter().rev() {
            left = (left - n).max(0);
            let next: f64 = (0..size.min(i64::from(count)))
                .map(|i| (left - i).max(0) as f64 / (size - i) as f64)
                .product();
            score += (missed - next) * bid.min(100) as f64;
            missed = next;
        }
        Some(score.round() as i64)
    }

    pub(crate) fn open_reserve(&self, action: &Offer) -> bool {
        if let Some(discount) = action.direct_ability().and_then(|b| b.release_discount()) {
            // During a run the deployment policy chooses the required
            // breaker. Outside it, release for a valuable install now.
            return self.view.run.is_none()
                && !self.view.active.is_corp()
                && matches!(self.view.phase, "action" | "response")
                && self
                    .rig()
                    .find(|p| action.card.as_ref() == Some(&p.uid))
                    .is_some_and(|host| {
                        host.stored.iter().any(|&(id, price)| {
                            i64::from(price) <= self.credits
                                && self
                                    .discounted_install(id, discount, 0, false)
                                    .is_some_and(|bid| bid >= 60)
                        })
                    });
        }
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

    /// Match the trigger that grants the heap choices. Before the
    /// threshold only the first printed option is available.
    fn tag_install_modes(
        &self,
        source: PrintId,
    ) -> Option<&'static [trace7_rules::cards::modes::OptionText]> {
        use trace7_rules::cards::{
            Event, effects,
            selection::{Instead, RunInstruction},
        };
        let d = definition(source)?;
        if !matches!(
            d.run_notes.instead,
            Some(Instead::Execute(RunInstruction::SourceTag(1)))
        ) {
            return None;
        }
        let threat = effects(source, Event::OwnTagApplied).find_map(|e| match e {
            Effect::RunInstruction(RunInstruction::AllModesAtThreat(n)) => Some(i64::from(n)),
            _ => None,
        })?;
        let offers = d.modes?.choices;
        Some(
            if self.view.runner.points.max(self.view.corp.points) >= threat {
                offers
            } else {
                offers.get(..1)?
            },
        )
    }

    /// Money needed to remove a fatal tag cannot also buy equipment.
    fn tag_install_bank(&self, cash: i64, clicks: i64, grip: i64, tags: i64) -> i64 {
        if self.fatal_tag_swap(tags) || self.tag_damage_at(tags, true) > grip {
            if self.clicks_to_clear_tags(tags, cash) > clicks {
                return -1;
            }
            let reserve =
                (self.view.runner.basic_remove_tag_cost() * tags - (clicks - tags)).max(0);
            cash - reserve
        } else {
            cash
        }
    }

    fn recovery_bid(&self, id: PrintId, discount: i16, cash: i64) -> Option<i64> {
        let full = i64::from(id.card().cost?);
        if (full - i64::from(discount)).max(0) > cash {
            return None;
        }
        self.discounted_install(id, discount, 0, false)
    }

    fn virus_recovery(&self, id: PrintId, cash: i64) -> Option<i64> {
        if !id.card().has_subtype("virus") || self.hand.iter().any(|p| p.id == Some(id)) {
            return None;
        }
        self.recovery_bid(id, 0, cash).filter(|&bid| bid > 0)
    }

    /// A heap return costs an extra click, but a pair also adds a
    /// grip card. Price only the better deployment: the two would
    /// otherwise claim the same credits and memory.
    pub(super) fn recover_virus_bid(&self, fee: i64) -> Option<i64> {
        if self.clicks < 2 || self.heap_locked() {
            return None;
        }
        let mut best = 0;
        let mut useful = std::collections::BTreeSet::new();
        for p in &self.view.runner.discard {
            let Some(id) = p.id else { continue };
            if !useful.contains(&id)
                && let Some(bid) = self.virus_recovery(id, self.credits - fee)
            {
                best = best.max(bid);
                useful.insert(id);
            }
        }
        if useful.is_empty() {
            return None;
        }
        // Returning, installing and running takes three clicks.
        if self.clicks < 3 {
            best = best.min(76);
        }
        let delay = if useful.len() > 1 { 0 } else { 10 };
        Some(self.priced((best - delay).max(0), fee))
    }

    pub(super) fn tagged_recovery(
        &self,
        source: PrintId,
        cash: i64,
        clicks: i64,
        grip: i64,
    ) -> Option<i64> {
        use trace7_rules::cards::{Event, effects, modes::Reward, selection::GripInstall};
        let modes = self.tag_install_modes(source)?;
        let r = &self.view.runner;
        let bank = self.tag_install_bank(cash, clicks, grip, r.tags + 1);
        if bank < 0 {
            return Some(-1000);
        }
        let mut best = 0;
        if !self.heap_locked() {
            for mode in modes {
                let Reward::InstallFromHeap { kind, discount } = mode.reward else {
                    continue;
                };
                for id in r
                    .discard
                    .iter()
                    .filter_map(|p| p.id)
                    .filter(|id| id.card().kind == kind)
                {
                    best = best.max(self.recovery_bid(id, discount, bank).unwrap_or_default());
                }
            }
        }
        // Taking the first tag can also license a discounted connection.
        // Count only the best purchase: these choices share one balance.
        if r.tags == 0
            && let Some(identity) = r.active_identity
        {
            for e in effects(identity, Event::TaggedFromZero) {
                let Effect::Runner(RunnerEffect::DiscountInstall {
                    cards: GripInstall::Connection,
                    amount,
                    ..
                }) = e
                else {
                    continue;
                };
                let bank = self.tag_install_bank(cash, clicks, grip - 1, 1);
                for id in self
                    .hand
                    .iter()
                    .filter_map(|p| p.id)
                    .filter(|id| id.card().has_subtype("connection"))
                {
                    best = best.max(self.recovery_bid(id, amount, bank).unwrap_or_default());
                }
            }
        }
        Some(if best > 0 { 10 * best - 135 } else { 0 })
    }

    fn pick_recovered(&self) -> Option<usize> {
        use trace7_rules::cards::modes::Reward;
        let source = self.view.run.as_ref()?.source?;
        let modes = self.tag_install_modes(source)?;
        let r = &self.view.runner;
        // The heap prompt can lack a focus card. Restrict it by the
        // actual run source and offered location, leaving triggered
        // installations from grip to their own policy.
        if !self.view.offers.iter().any(|a| {
            a.pick_purpose == Some("install")
                && r.discard.iter().any(|p| Some(&p.uid) == a.card.as_ref())
        }) {
            return None;
        }
        let bank = self.tag_install_bank(self.credits, self.clicks, self.hand.len() as i64, r.tags);
        self.view
            .offers
            .iter()
            .enumerate()
            .rev()
            .filter_map(|(i, o)| {
                if o.pick_purpose != Some("install") {
                    return None;
                }
                if o.mode.as_deref() == Some("decline") {
                    return Some((i, 1));
                }
                let id = o.id?;
                if o.play_warning || !r.discard.iter().any(|p| Some(&p.uid) == o.card.as_ref()) {
                    return None;
                }
                let discount = modes.iter().find_map(|entry| match entry.reward {
                    Reward::InstallFromHeap { kind, discount } if kind == id.card().kind => {
                        Some(discount)
                    }
                    _ => None,
                })?;
                Some((i, self.recovery_bid(id, discount, bank).unwrap_or_default()))
            })
            .max_by_key(|(_, score)| *score)
            .map(|(i, _)| i)
    }

    /// Already discarded copies stay usable. Only the next trash can
    /// be diverted, and only by an active, unspent opposing identity.
    fn heap_intercepted(&self) -> bool {
        let c = &self.view.corp;
        !c.identity_used.contains(&true)
            && c.active_identity
                .and_then(definition)
                .is_some_and(|d| d.modifiers.contains(&Modifier::RemoveBeforeHeap))
    }

    fn replay_sacrifice(&self, p: &Seen) -> bool {
        recycle(p)
            && (self.hand.iter().any(|q| q.id == p.id)
                || (!self.heap_locked()
                    && (!self.heap_intercepted()
                        || self.view.runner.discard.iter().any(|q| q.id == p.id))))
    }

    pub(crate) fn heap_locked(&self) -> bool {
        self.view.servers.iter().flat_map(|s| &s.root).any(|p| {
            p.rezzed
                && !p.suppressed
                && rules(p).is_some_and(|d| d.modifiers.contains(&Modifier::LockHeap))
        })
    }

    /// Estimate a discounted install from the remaining registration.
    /// Require at least one affordable fresh tool in expectation.
    pub(super) fn stack_install_value(&self, d: &Definition, cost: i64) -> Option<i64> {
        if let [Effect::Runner(RunnerEffect::ReserveToProgram(discount))] = d.play {
            if self.view.runner.deck == 0 {
                return Some(0);
            }
            let Some(pool) = self.remaining_stack() else {
                return Some(74);
            };
            // Reveal stops at the first program. Weight the chance of a
            // useful, payable hit by remaining copies of programs only.
            let (mut total, mut useful) = (0, 0);
            for (id, copies) in pool {
                if copies == 0 || id.card().kind != Kind::Program {
                    continue;
                }
                total += i64::from(copies);
                if self
                    .discounted_install(id, *discount, cost, false)
                    .is_some_and(|v| v > 1)
                {
                    useful += i64::from(copies);
                }
            }
            return Some(74 * useful / total.max(1));
        }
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
        if self.heap_locked() {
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
            [Effect::TrashStackAndInstall { discount, .. }]
            | [Effect::Runner(RunnerEffect::ReserveToProgram(discount))] => (*discount, false),
            [Effect::Runner(RunnerEffect::InstallEquipment { discount, charge })] => {
                (*discount, *charge)
            }
            _ => {
                let discount = d
                    .abilities
                    .iter()
                    .find_map(|b| b.release_discount())
                    .or_else(|| reserve(d).map(|(_, discount)| discount))?;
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
                if a.answer == Some(false) || a.mode.as_deref() == Some("decline") {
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
