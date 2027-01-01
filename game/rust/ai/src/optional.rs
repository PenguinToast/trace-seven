//! Prices and consequences for optional prompts. A decline ranks above an
//! unknown answer. Only weigh benefits that are public on this decision.
use super::*;
use trace7_rules::{cards::ai::Optional, observation::Interaction};

impl Seat<'_> {
    /// Compare the two answers to this question. The optional trace
    /// starts for free and is priced again when the actual bid opens.
    pub(crate) fn voluntary_trigger(&self, a: &Offer) -> Option<i64> {
        use trace7_rules::cards::{RunnerEffect, TurnQuestion};
        let answer = a.answer?;
        let take = match a.question? {
            TurnQuestion::RevealTopToGrip | TurnQuestion::RequestExposure if !self.corp() => true,
            TurnQuestion::Instruction(Effect::Runner(RunnerEffect::HostStack { count }))
                if !self.corp() =>
            {
                // The held card expires this turn and cannot cover damage.
                // Keep a draw available and a click to use what we reveal.
                count > 0
                    && self.view.runner.deck > i64::from(count)
                    && !self.view.active.is_corp()
                    && self.clicks > 0
                    && Self::held_as_hand(self.view.focus.as_ref()?)
            }
            TurnQuestion::SpendPowerForDraw(_, n) if !self.corp() => {
                let runner = &self.view.runner;
                n > 0
                    && runner.deck > 0
                    && runner.draw_limit != Some(0)
                    && (runner.hand_size as i64) < runner.limit.max(1)
            }
            TurnQuestion::Instruction(Effect::TrashTopRd) if self.corp() => {
                self.sell_rd_top(self.view.focus.as_ref()?.print()?)
            }
            TurnQuestion::Instruction(Effect::Corp(
                trace7_rules::cards::CorpEffect::SelectCards(
                    trace7_rules::cards::Selection::OfferFaceup,
                ),
            )) if self.corp() => self.disclose_agenda(),
            TurnQuestion::Instruction(Effect::Gain(n) | Effect::Load(n)) => n > 0,
            TurnQuestion::Instruction(Effect::Take(n)) if self.corp() => n > 0,
            TurnQuestion::Instruction(Effect::Damage(_, n)) if self.corp() => n > 0,
            TurnQuestion::Instruction(Effect::Tag(n)) if self.corp() => {
                let r = &self.view.runner;
                let price = cost(a);
                // A free tag needs no immediate follow-up. Spend the
                // credit and counter if it unlocks a real payoff or
                // forces a more expensive removal.
                n > 0
                    && (price == 0
                        || price <= i64::from(n) * r.basic_remove_tag_cost()
                            && (self.tag_payoffs()
                                || !r.tagged()
                                    && (self.credits > price
                                        || self.rig().any(|p| {
                                            printed(p).is_some_and(|c| c.kind == Kind::Resource)
                                        }))))
            }
            TurnQuestion::Instruction(Effect::Corp(trace7_rules::cards::CorpEffect::Purge))
                if self.corp() =>
            {
                self.useful_free_purge()
            }
            TurnQuestion::Instruction(Effect::RecoverSelf) if self.corp() => true,
            TurnQuestion::Instruction(Effect::RecycleSelfFromArchives) if self.corp() => {
                // Keep a known order unless R&D is close to running out.
                self.view.corp.deck <= 2 || self.memory.knowledge.prefix().next().is_none()
            }
            TurnQuestion::Instruction(Effect::GainOrDraw {
                credits,
                cards,
                both_if_tagged: false,
                ..
            }) if !self.corp()
                && self
                    .view
                    .focus
                    .as_ref()
                    .and_then(rules)?
                    .runner_gain_or_draw()
                    .is_some() =>
            {
                self.choose_refill(credits, cards, None).draw == 0
            }
            TurnQuestion::Instruction(Effect::GainOrDraw {
                credits,
                cards,
                both_if_tagged: false,
                ..
            }) if self.corp() => {
                // Yes takes the credits. Use the same comparison as
                // the equivalent multi-mode prompt.
                !self.draw_over_income(None, credits, cards)
            }
            TurnQuestion::Instruction(Effect::Trace(_)) if self.corp() => {
                let t = self.view.focus.as_ref().and_then(rules)?.trace?;
                if !t.single_tag() && !t.only_stake(Effect::UnpreventableTag(1)) {
                    return None;
                }
                true
            }
            TurnQuestion::FlipForCreditOrDraw if !self.corp() => true,
            TurnQuestion::ClicksForDelayedTag(n, tags) if !self.corp() => {
                // Extra actions this turn cannot clear a tag arriving at turn end.
                let total = self.view.runner.tags + i64::from(tags);
                n > 0 && (tags == 0 || self.keep_tag(total) || self.minor_tag(total))
            }
            TurnQuestion::Instruction(Effect::DrawFor(trace7_rules::Side::Corp, 1))
                if !self.corp() =>
            {
                self.force_corp_draw()
            }
            _ => return None,
        };
        Some(if answer == take { 121 } else { 0 })
    }

    fn force_corp_draw(&self) -> bool {
        let corp = &self.view.corp;
        if corp.deck <= 1 {
            return true;
        }
        let memory = &self.memory.knowledge;
        let agenda = |p: PrintId| p.card().kind == Kind::Agenda;
        let head = memory.top().map(agenda);
        // Preserve a known prize, or refresh a disappointing access.
        if let Some(run) = self
            .view
            .run
            .as_ref()
            .filter(|r| !r.no_access && !r.no_steal)
        {
            if run.server == "hq" {
                if let Some(valuable) = head {
                    return valuable;
                }
                if memory.known_hq().any(agenda) {
                    return false;
                }
                if memory.known_hq().count() == corp.hand_size {
                    return true;
                }
            } else if run.server == "rd"
                && let Some(valuable) = head
            {
                return !valuable;
            }
        }
        // Otherwise press a full HQ without giving a card-starved Corp
        // another option to play for free.
        corp.hand_size as i64 >= corp.limit
    }

    /// At equal cost a repeatable bypass preserves a possible extra
    /// central access. Do not trade a decoder-required pass for a tag.
    pub(crate) fn paid_bypass_worth(
        &self,
        site: &str,
        ice: &Seen,
        normal: Option<crate::encounter::LayerCost>,
        fee: i64,
        held: &crate::accounts::AbilityFunds,
    ) -> bool {
        if self.needs_decoder(site, ice) {
            return false;
        }
        let Some(price) = normal else { return true };
        let cost = crate::encounter::LayerCost::enter(ice)
            .plus(price)
            .ordinary(held);
        cost > fee
            || cost == fee
                && matches!(site, "rd" | "hq")
                && !Self::pass_without_decoder(ice)
                && self.unbroken_bonus(site == "rd", Some(true)) > 0
    }

    fn bypass(&self, a: &Offer) -> bool {
        let Some(run) = &self.view.run else {
            return false;
        };
        let Some(ice) = &run.ice else { return false };
        let site = self.server(&run.server);
        let accounts = self.runner_accounts(site);
        if a.click_cost == 0
            && a.credit_cost > 0
            && self.ice_threat(ice) > 0
            && crate::runner::paid_bypass(ice, site, ice.subs.len(), self.rig(), true)
                == Some(a.credit_cost)
        {
            return self.paid_bypass_worth(
                &run.server,
                ice,
                self.funded_rows(ice, &accounts.program),
                a.credit_cost,
                &accounts.program,
            );
        }
        self.prefer_bypass(
            &run.server,
            ice,
            a.credit_cost + a.click_cost,
            self.credits + run.credits + accounts.ordinary,
            self.funded_rows(ice, &accounts.program),
            &accounts.program,
        )
    }

    pub(crate) fn prefer_bypass(
        &self,
        site: &str,
        ice: &Seen,
        spend: i64,
        budget: i64,
        price: Option<crate::encounter::LayerCost>,
        held: &crate::accounts::AbilityFunds,
    ) -> bool {
        let entry = crate::encounter::LayerCost::enter(ice);
        if self.ice_threat(ice) == 0 && entry.ordinary(held) == 0 || self.needs_decoder(site, ice) {
            return false;
        }
        // Credits on this run can fund a conventional break. Losing a card
        // or a power counter has an opportunity cost even at zero credits.
        price.is_none_or(|rows| {
            let normal = entry.plus(rows).ordinary(held);
            normal > spend.max(1) || normal > budget
        })
    }

    fn extra_break(&self, a: &Offer, eligible: &[usize]) -> bool {
        let Some(ice) = self.view.run.as_ref().and_then(|r| r.ice.as_ref()) else {
            return false;
        };
        eligible.iter().filter_map(|&i| ice.subs.get(i)).any(|row| {
            let risk = self.threat(row);
            risk > 0 && (risk >= 60 || risk >= a.credit_cost * 12)
        })
    }

    /// This is the fallback for an otherwise unclassified, cost-free
    /// offer. Focus alone does not make a prompt the card's upkeep.
    pub(crate) fn generic_yes(&self, a: &Offer) -> bool {
        a.answer == Some(true)
            && self.view.phase == "choice"
            && (a.pick_purpose == Some(PickPurpose::Optional)
                || a.pick_purpose.is_none() && a.mode.is_some())
            && a.question.is_none()
            && a.interaction.is_none()
            && self.view.accessing.is_none()
            && a.credit_cost == 0
            && a.click_cost == 0
            && (self.view.focus.is_none()
                || !self.corp() && a.id.is_none() && self.runner_prompt(a).is_none())
    }

    fn prefers_tags(&self) -> bool {
        let pays = |id| definition(id).is_some_and(|d| d.tagged_central_access().is_some());
        self.own.is_some_and(|list| list.keys().copied().any(pays))
            || self.rig().filter_map(|p| p.id).any(pays)
    }

    fn accept_extra_tag(&self) -> bool {
        self.can_clear_extra_tag()
            || self.prefers_tags()
                && !self.memory.knowledge.tag_plan(self.opponent)
                && self.tag_damage(self.view.runner.tags + 1) == 0
    }

    fn can_clear_extra_tag(&self) -> bool {
        self.can_clear_tag_after(self.clicks, self.credits)
    }

    pub(super) fn can_clear_tag_after(&self, clicks: i64, credits: i64) -> bool {
        let total = self.view.runner.tags + 1;
        clicks >= self.clicks_to_clear_tags(total, credits)
    }

    pub(crate) fn start_tag_removal(root: &Seen) -> i64 {
        if !root.rezzed || root.suppressed {
            return 0;
        }
        let Some(d) = rules(root) else {
            return 0;
        };
        d.ai.iter()
            .filter_map(|h| match h {
                Hint::MandatoryTurnStart(start) => Some(*start),
                _ => None,
            })
            .flatten()
            .filter_map(|e| match e {
                Effect::RemoveTags(n) => Some(i64::from(*n)),
                _ => None,
            })
            .sum()
    }

    /// Physical tags carried through the next Corp turn start. Discount
    /// only compulsory removals on active, visible copies. A Runner is
    /// still tagged for the run, access and the rest of the current turn.
    pub(crate) fn tags_at_corp_action(&self, tags: i64) -> i64 {
        // A mid-turn trace can enable an operation on this very turn.
        if self.view.active.is_corp() || tags <= 0 {
            return tags.max(0);
        }
        self.tags_at_next_corp_start(tags)
    }

    /// Cross a real turn boundary even if the Corp still has actions.
    /// A source with compulsory relief may first give a tag at Corp end.
    /// Its final counter gives the tag but retires it before the removal.
    pub(crate) fn tags_at_next_corp_start(&self, mut tags: i64) -> i64 {
        use trace7_rules::cards::{Event, effects};
        for p in self.view.servers.iter().flat_map(Server::root_contents) {
            let remove = Self::start_tag_removal(p);
            if remove == 0 {
                continue;
            }
            if self.view.active.is_corp()
                && let Some(id) = p.id
            {
                for e in effects(id, Event::TurnEnded) {
                    if let Effect::Tag(n) = e {
                        tags += i64::from(n);
                    }
                }
                if p.counters.power == 1
                    && effects(id, Event::TurnEnded).any(|e| matches!(e, Effect::Countdown))
                    && effects(id, Event::Emptied).any(|e| matches!(e, Effect::TrashSelf))
                {
                    continue;
                }
            }
            tags -= remove;
        }
        tags.max(0)
    }

    /// Clearing for the next Corp action is a different deadline from
    /// becoming untagged for an immediate play or a live encounter.
    pub(crate) fn clicks_before_tag_reply(&self, tags: i64, credits: i64) -> i64 {
        self.clicks_to_clear_tags(self.tags_at_corp_action(tags), credits)
    }

    /// Assume basic actions only, with no run credits after the run ends.
    /// The Runner can take one credit for each missing credit.
    pub(crate) fn clicks_to_clear_tags(&self, tags: i64, credits: i64) -> i64 {
        tags + (self.view.runner.basic_remove_tag_cost() * tags - credits).max(0)
    }

    fn take_pass_clicks(&self, source: &Seen, site: &Server, gain: u8, keep_through: u8) -> bool {
        if gain == 0 {
            return false;
        }
        // Count grants across all runs this turn, just as the passage ledger
        // does. The first grant that keeps the program costs nothing.
        let runner = &self.view.runner;
        if runner.passage.click_gains.saturating_add(1) <= keep_through {
            return true;
        }
        // Cash in the program for a last action after allowing for tags.
        // With actions to spare, save the install for a useful repeat run.
        if self.clicks <= self.clicks_before_tag_reply(runner.tags, self.credits) {
            return true;
        }
        let target = !site.root_slots().is_empty()
            || match site.id.as_str() {
                "hq" => self.view.corp.hand_size > 0,
                "rd" => self.view.corp.deck > 0,
                _ => false,
            }
            || self.independent_run_reward(&site.id, None, None);
        let hosted = site
            .ice
            .iter()
            .any(|ice| ice.hosted.iter().any(|p| p.uid == source.uid));
        !hosted
            || !target
            || self
                .passage(&site.ice, self.credits, self.hand.len() as i64)
                .is_none()
    }

    pub(super) fn runner_prompt(&self, a: &Offer) -> Option<i64> {
        // Some program searches disclose the three allowed piles but
        // no focus. Never prefer an empty or locked pile over a search.
        use trace7_rules::cards::selection::ProgramArea;
        if self.view.offers.len() == ProgramArea::ALL.len()
            && ProgramArea::ALL.iter().all(|area| {
                self.view
                    .offers
                    .iter()
                    .any(|o| o.mode.as_deref() == Some(area.name()))
            })
        {
            let (cards, area) = match a.mode.as_deref()? {
                "heap" if !self.heap_locked() => (&self.view.runner.discard[..], ProgramArea::Heap),
                "grip" => (self.hand, ProgramArea::Grip),
                "stack" if self.view.runner.deck > 0 => return Some(100),
                _ => return Some(0),
            };
            let known = cards.iter().filter_map(|p| p.id).any(|id| {
                self.rig()
                    .filter_map(rules)
                    .filter_map(|d| self.searched_program(d.program_host?, id, area, None))
                    .any(|from| {
                        self.install_price(id, from, None, None)
                            .is_some_and(|(pool, _)| pool <= self.credits)
                    })
            });
            return Some(if known { 110 } else { 0 });
        }
        if let Some(priority) = self.run_reward(a) {
            return Some(priority);
        }
        if let Some(priority) = self.sale_priority(a) {
            return Some(priority);
        }
        let take = |accept| if accept { 121 } else { 0 };
        if let Some(interaction) = &a.interaction {
            return Some(match interaction {
                Interaction::Sabotage(_)
                | Interaction::ThreatPurchase(_)
                | Interaction::IcePick(_)
                | Interaction::CommitSelection { .. }
                | Interaction::ShuffleFromHq
                | Interaction::Alternatives { .. }
                | Interaction::Search { .. }
                | Interaction::SwapOnAccess { .. }
                | Interaction::InstallSites(_)
                | Interaction::ReleaseProgram(_)
                | Interaction::MoveHost { .. }
                | Interaction::PlaceAdvancement(_)
                | Interaction::RecoverAgenda(_)
                | Interaction::Recover { .. } => return None,
                Interaction::EffectsGroup(mask) => self.partition_value(*mask)?,
                Interaction::VirusPayment { on_source } => take(*on_source),
                Interaction::CombinedPump { fee } => {
                    let tool = self.view.focus.as_ref()?;
                    let ice = self.view.run.as_ref()?.ice.as_ref()?;
                    let total = self.breaker_price(tool, ice)?;
                    -(total - a.amount? - i64::from(*fee)).abs()
                }
                Interaction::ExtraBreak { eligible } => take(self.extra_break(a, eligible)),
                // Joint bypass payments may let us either remove the
                // program or spend its remaining power. Keep the copy.
                Interaction::Bypass if self.bypass(a) => {
                    take(true) + i64::from(a.counters_spent > 0)
                }
                Interaction::Bypass => take(false),
                Interaction::Derez { effective } if a.answer.is_some() => {
                    take(*effective && a.answer == Some(true))
                }
                Interaction::Derez { effective } => {
                    // Spend the minimum amount that succeeds, otherwise zero.
                    i64::from(*effective) * 100_000 - a.amount?
                }
                // The tag-based fee is already paid. Choosing fewer accesses
                // cannot get it back, and the game caps the eligible cards.
                Interaction::AccessCount => {
                    self.choose_additional(a.amount.or_else(|| a.answer.map(i64::from))?)
                }
                Interaction::AccessFee => take(a.answer == Some(true)),
                Interaction::PaidAccess {
                    server,
                    covered,
                    extra,
                    funds,
                } => {
                    if self.useful_paid_access(
                        self.server(server.id()),
                        *covered,
                        i64::from(*extra),
                        i64::from(*funds),
                        self.view.run.as_ref().and_then(|r| r.source),
                    ) {
                        121
                    } else {
                        -1
                    }
                }
                Interaction::GainCredits(n) => take(*n > 0),
                Interaction::ExchangeStolen(uid) => self.stolen_exchange(a, uid)?,
                Interaction::AddCounters(n) => take(*n > 0),
                Interaction::Draw(n) => take(*n > 0 && self.view.runner.deck > 0),
                Interaction::OptionalDraw(n) => {
                    let runner = &self.view.runner;
                    let cards = i64::from(*n).min(runner.deck);
                    let fee = self
                        .view
                        .offers
                        .iter()
                        .find(|o| o.answer == Some(true))
                        .map_or(0, |o| o.credit_cost + o.click_cost);
                    // Price both answers against the same offer. A draw
                    // during subroutine resolution can cover the remaining
                    // rows and the hit for an incomplete encounter.
                    let hit = self.ice().map_or(0, |ice| self.unbroken_damage(ice));
                    let useful = cards > 0
                        && runner.draw_limit != Some(0)
                        && (fee == 0
                            || hit > 0 && runner.hand_size as i64 <= hit
                            || (runner.hand_size as i64) < runner.limit && fee <= cards);
                    take(a.answer? == useful)
                }
                Interaction::OptionalSabotage(terms) => {
                    let useful = terms.draw > 0 && self.view.runner.deck > 0
                        || terms.amount > 0
                            && (self.view.corp.deck > 0 || self.view.corp.hand_size > 0);
                    take(a.answer? == useful)
                }
                Interaction::TrashForAccess { extra } => {
                    let n = a.amount?;
                    let grip = self.hand.len() as i64;
                    // Extra accesses accrue in whole batches. Do not throw
                    // away the last cards shielding the Runner from damage.
                    extra * 4 - n - (2 + n - grip).max(0) * 8
                }
            });
        }
        if a.answer != Some(true) {
            return None;
        }
        if let Some(trace7_rules::cards::TurnQuestion::RandomTrashToKeep) = a.question {
            let grip = self.hand.len() as i64 - 1;
            if grip
                < 1.max(self.tag_damage(self.view.runner.tags))
                    .max(self.score_exposure())
                || self.response_risk(
                    grip,
                    self.credits,
                    self.view.corp.points.max(self.view.runner.points),
                )
            {
                return Some(take(false));
            }
            let paid_event = |id: PrintId| {
                id.card().kind == Kind::Event && id.card().cost.is_some_and(|c| c > 0)
            };
            let uses = self
                .hand
                .iter()
                .filter_map(|p| p.id)
                .filter(|id| paid_event(*id))
                .count();
            return Some(take(
                uses >= 2
                    || self
                        .remaining_stack()
                        .is_none_or(|deck| deck.into_iter().any(|(id, n)| n > 0 && paid_event(id))),
            ));
        }
        if a.pick_purpose == Some(PickPurpose::Run) {
            // The earlier effect has resolved. Compare the remaining legal
            // routes against stopping, without charging the play cost twice.
            return Some(take(a.run_targets.iter().any(|site| self.run(site, 0) > 0)));
        }
        if a.pick_purpose == Some(PickPurpose::IncludeInBreach) {
            // Including a new root does not displace a prior access.
            return Some(take(true));
        }
        if a.pick_purpose == Some(PickPurpose::AccessLimit) {
            return Some(0);
        }
        let source = self.view.focus.as_ref().or(self.view.accessing.as_ref())?;
        if rules(source)?.ai.iter().any(|h| {
            matches!(
                h,
                Hint::Setup(trace7_rules::cards::ai::Setup::BreakerSearch)
            )
        }) && let Some(selected) = a.id
            && (self.install_core(selected) > self.hand.len() as i64
                || self.exposure_after_install(cost(a)))
        {
            return Some(take(false));
        }
        let rule = rules(source)?;
        if let Some(useful) = self.buy_encounter_subtype(source) {
            return Some(take(useful));
        }
        // The power-limited R&D filter clears a known miss from the
        // next breach and advances a draw payout. The other filter
        // costs a tag, so this calculation doesn't apply to it.
        if rule.reaction(trace7_rules::Event::LeftRdCard).is_some()
            && trace7_rules::cards::effects(source.id?, trace7_rules::Event::Emptied)
                .any(|e| matches!(e, Effect::Draw(_)))
            && let Some(seen) = self.view.accessing.as_ref().and_then(|p| p.id)
        {
            return Some(take(seen.card().kind != Kind::Agenda));
        }
        if let Some(required) = rule.root_install_draw_cost() {
            return Some(take(self.view.runner.deck >= required));
        }
        if rule.first_success_look() {
            return Some(take(true));
        }
        rule.ai.iter().find_map(|h| {
            if let Hint::PassClicks { gain, keep_through } = *h
                && self.view.phase == "choice"
                && self.view.focus.is_some()
                && a.pick_purpose.is_none()
                && a.mode.is_none()
                && a.question.is_none()
                && a.credit_cost == 0
                && a.click_cost == 0
            {
                let site = self.server(&self.view.run.as_ref()?.server);
                return Some(take(self.take_pass_clicks(
                    source,
                    site,
                    gain,
                    keep_through,
                )));
            }
            // Accept an offered installation immediately after the search,
            // or take the free counter increasing the next breach.
            if matches!(
                h,
                Hint::Setup(
                    trace7_rules::cards::ai::Setup::BreakerSearch
                        | trace7_rules::cards::ai::Setup::GrowingAccess
                )
            ) {
                return Some(take(true));
            }
            let Hint::Optional(choice) = h else {
                return None;
            };
            Some(take(match choice {
                Optional::PayToBypass => self.bypass(a),
                Optional::PayToAvoidTag => {
                    let safe = self.prefers_tags()
                        && !self.memory.knowledge.tag_plan(self.opponent)
                        && self.tag_damage(self.view.runner.tags + 1) == 0
                        && !self
                            .rig()
                            .any(|p| printed(p).is_some_and(|c| c.kind == Kind::Resource));
                    !(safe
                        || a.credit_cost > self.view.runner.basic_remove_tag_cost()
                            && self.can_clear_extra_tag())
                }
                Optional::TagToKeepBadPublicity => {
                    self.view.corp.bad_pub > 0 && self.accept_extra_tag()
                }
                Optional::TagForAccess => {
                    a.pick_purpose == Some(PickPurpose::Optional)
                        && self.view.run.as_ref().is_some_and(|r| !r.no_access)
                        && self.accept_extra_tag()
                }
            }))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use trace7_rules::{Action, Side, puzzle::Position, run::Choice};

    #[test]
    fn sabotage_uses_the_current_offer_even_when_its_source_is_not_focused() {
        let mut pilot = crate::tests::pilot::Pilot::open(serde_json::json!({
            "side":"runner", "clicks":4,
            "corp":{"identity":"the_syndicate_profit_over_principle", "credits":5,
                "hand":["offworld_office"], "deck":["hedge_fund"]},
            "runner":{"identity":"the_catalyst_convention_breaker", "credits":10,
                "hand":["sure_gamble"],"deck":["creative_commission"]},
            "rig":[{"id":"nga","counters":{"power":1}}]
        }));
        pilot.until_action();
        pilot.apply(Action::Run("rd".into()));
        for _ in 0..24 {
            if pilot.game.actions().contains(&Action::Answer(true)) {
                break;
            }
            pilot.pass();
        }
        let menu = pilot.game.actions();
        assert!(menu.contains(&Action::Answer(true)));
        assert!(menu.contains(&Action::Answer(false)));
        assert!(pilot.game.observe(Side::Corp, &menu).is_err());
        let mut view = pilot.game.observe(Side::Runner, &menu).unwrap();
        view.focus = None;
        for offer in &view.offers {
            let Some(Interaction::OptionalSabotage(terms)) = &offer.interaction else {
                panic!("missing optional sabotage quote");
            };
            assert_eq!((terms.amount, terms.draw), (1, 0));
        }
        for _ in 0..2 {
            let i = choose(&view, ARCHITECT).unwrap();
            assert_eq!(view.offers[i].answer, Some(true));
            view.offers.reverse();
        }
    }

    #[test]
    fn an_optional_draw_needs_a_card_left_after_the_stack_trash() {
        for count in [1, 2] {
            let position: Position = serde_json::from_value(serde_json::json!({
                "id":"stack-cost", "side":"corp", "clicks":3,
                "target":{"kind":"points"},
                "corp":{"identity":"the_syndicate_profit_over_principle", "credits":5,
                    "hand":["nico_campaign"], "deck":["hedge_fund"]},
                "runner":{"identity":"the_catalyst_convention_breaker", "credits":5,
                    "deck":vec!["sure_gamble";count]},
                "rig":["lago_paranoa_shelter"]
            }))
            .unwrap();
            let mut g = position.open().unwrap();
            for _ in 0..8 {
                let menu = g.actions();
                if menu.contains(&Action::Answer(true)) {
                    break;
                }
                let action = menu
                    .into_iter()
                    .find(|a| matches!(a, Action::Install { .. }))
                    .unwrap_or(Action::Continue);
                g.apply(action).unwrap();
            }
            let menu = g.actions();
            assert!(menu.contains(&Action::Answer(true)));
            assert!(menu.contains(&Action::Answer(false)));
            let view = g.observe(Side::Runner, &menu).unwrap();
            let answer = menu[choose(&view, ARCHITECT).unwrap()].clone();
            assert_eq!(answer, Action::Answer(count == 2));
            g.apply(answer).unwrap();
            assert_eq!(g.runner.hand.len(), count - 1);
            assert_eq!(g.runner.discard.len(), count - 1);
        }
    }

    #[test]
    fn an_offered_counter_is_valuable_only_on_the_accepting_branch() {
        for card in ["upya", "consume"] {
            let position: Position = serde_json::from_value(serde_json::json!({
                "id":"optional-counter", "side":"runner", "clicks":4,
                "target":{"kind":"points"},
                "corp":{"identity":"the_syndicate_profit_over_principle", "credits":5,
                    "hand":["offworld_office"],"deck":["pad_campaign","hedge_fund"]},
                "runner":{"identity":"the_catalyst_convention_breaker", "credits":10,
                    "hand":["sure_gamble"],"deck":["creative_commission"]},
                "rig":[card]
            }))
            .unwrap();
            let mut g = position.open().unwrap();
            let mut ran = false;
            for _ in 0..32 {
                let menu = g.actions();
                if menu.contains(&Action::Answer(true)) {
                    break;
                }
                let action = if let Some(trash) = menu
                    .iter()
                    .find(|a| matches!(a, Action::Encounter(Choice::Trash(_))))
                {
                    trash.clone()
                } else if !ran && menu.contains(&Action::Run("rd".into())) {
                    ran = true;
                    Action::Run("rd".into())
                } else {
                    Action::Continue
                };
                g.apply(action).unwrap();
            }
            let menu = g.actions();
            assert!(ran);
            assert!(g.observe(Side::Corp, &menu).is_err());
            let mut view = g.observe(Side::Runner, &menu).unwrap();
            assert_eq!(view.offers.len(), 2);
            for (action, offer) in menu.iter().zip(&view.offers) {
                let Action::Answer(yes) = action else {
                    panic!("missing counter choice: {action:?}")
                };
                assert_eq!(offer.answer, Some(*yes));
                assert_eq!(
                    offer.interaction,
                    yes.then_some(Interaction::AddCounters(1))
                );
            }
            // The preference belongs to the answer, independently of menu order.
            for _ in 0..2 {
                let i = choose(&view, ARCHITECT).unwrap();
                assert_eq!(view.offers[i].answer, Some(true), "{card}");
                view.offers.reverse();
            }
            let yes = view
                .offers
                .iter_mut()
                .find(|o| o.answer == Some(true))
                .unwrap();
            yes.interaction = None;
            let i = choose(&view, ARCHITECT).unwrap();
            assert_eq!(
                view.offers[i].answer,
                Some(false),
                "an unknown prompt still needs consent"
            );
        }
    }

    #[test]
    fn take_free_income_from_either_scoring_area() {
        use trace7_rules::{Event, id};
        for side in [Side::Corp, Side::Runner] {
            let mut p = crate::tests::pilot::Pilot::rig(Side::Corp);
            let mut ssl = p.game.corp.deck.pop().unwrap();
            ssl.id = id("ssl_endorsement").unwrap();
            ssl.credits = 3;
            ssl.faceup = true;
            let uid = ssl.uid;
            match side {
                Side::Corp => p.game.corp.scored.push(ssl),
                Side::Runner => p.game.runner.scored.push(ssl),
            }
            let before = p.game.corp.credits;
            p.game
                .ask(
                    Side::Corp,
                    Side::Corp,
                    uid,
                    Effect::Resolve(Event::TurnStarted),
                )
                .unwrap();
            assert_eq!(p.step().answer, Some(true));
            assert_eq!(p.game.corp.credits, before + 3);
        }
    }

    #[test]
    fn compare_free_draw_to_cash_without_emptying_rd_or_overfilling_hq() {
        use trace7_rules::{Event, id};
        for (cash, hand, left, gain) in [
            (8, 0, 8, false),
            (2, 0, 8, true),
            (8, 0, 2, true),
            (8, 4, 4, true),
        ] {
            let mut p = crate::tests::pilot::Pilot::rig(Side::Corp);
            p.game.corp.identity.id = id("sportsmetal_go_big_or_go_home").unwrap();
            p.game.corp.credits = cash;
            p.game.draw(Side::Corp, hand).unwrap();
            p.game.corp.deck.truncate(left);
            p.game
                .ask(
                    Side::Corp,
                    Side::Corp,
                    p.game.corp.identity.uid,
                    Effect::Resolve(Event::Stolen),
                )
                .unwrap();
            assert_eq!(p.step().answer, Some(gain));
            assert_eq!(p.game.corp.hand.len(), hand + if gain { 0 } else { 2 });
            assert_eq!(p.game.corp.credits, cash + if gain { 2 } else { 0 });
        }
    }

    #[test]
    fn take_a_free_purge_only_if_it_has_a_safe_payoff() {
        use trace7_rules::{Event, id};
        for (name, virus, lose_hq, purge) in [
            ("fermenter", 2, false, true),
            ("fermenter", 0, false, false),
            ("clot", 0, false, true),
            ("fermenter", 2, true, false),
        ] {
            let mut p = crate::tests::pilot::Pilot::rig(Side::Corp);
            let mut tool = p.game.runner.deck.pop().unwrap();
            tool.id = id(name).unwrap();
            tool.faceup = true;
            tool.virus = virus;
            p.game.rig.push(tool);
            if lose_hq {
                let mut plant = p.game.runner.deck.pop().unwrap();
                plant.id = id("heliamphora").unwrap();
                plant.faceup = true;
                p.game.rig.push(plant);
            }
            p.game.corp.deck[0].id = id("cyberdex_virus_suite").unwrap();
            p.game.draw(Side::Corp, 1).unwrap();
            let uid = p.game.corp.hand[0].uid;
            p.game
                .ask(
                    Side::Corp,
                    Side::Corp,
                    uid,
                    Effect::Resolve(Event::Accessed),
                )
                .unwrap();
            assert_eq!(p.step().answer, Some(purge), "{name}");
            if virus > 0 {
                assert_eq!(p.game.rig[0].virus, if purge { 0 } else { virus });
            }
        }
    }

    #[test]
    fn collect_free_damage_and_recover_archived_cards() {
        use trace7_rules::{Event, id};
        for (name, event) in [
            ("salvo_testing", Event::AgendaScored),
            ("marilyn_campaign", Event::TrashedRezzed),
            ("subliminal_messaging", Event::TurnStarted),
        ] {
            let mut p = crate::tests::pilot::Pilot::rig(Side::Corp);
            p.game.draw(Side::Runner, 1).unwrap();
            let mut card = p.game.corp.deck.pop().unwrap();
            card.id = id(name).unwrap();
            card.faceup = true;
            let uid = card.uid;
            if event == Event::AgendaScored {
                p.game.corp.scored.push(card);
            } else {
                p.game.corp.discard.push(card);
            }
            p.game
                .ask(Side::Corp, Side::Corp, uid, Effect::Resolve(event))
                .unwrap();
            assert_eq!(p.step().answer, Some(true), "{name}");
            match event {
                Event::AgendaScored => assert_eq!(p.game.runner.core, 1),
                Event::TrashedRezzed => assert_eq!(p.game.corp.deck.len(), 8),
                _ => assert_eq!(p.game.corp.hand.len(), 1),
            }
        }
    }

    #[test]
    fn offer_the_free_trace_then_price_the_actual_bid() {
        use trace7_rules::{Event, id};
        let mut p = crate::tests::pilot::Pilot::rig(Side::Corp);
        p.game.corp.identity.id = id("nbn_controlling_the_message").unwrap();
        p.game.corp.credits = 5;
        p.game
            .ask(
                Side::Corp,
                Side::Corp,
                p.game.corp.identity.uid,
                Effect::Resolve(Event::FirstInstalledCorpTrash),
            )
            .unwrap();
        assert_eq!(p.step().answer, Some(true));
        assert!(p.observe().trace.is_some());
        // It can tax the Runner at base strength without losing the bank.
        assert_eq!(p.step().amount, Some(0));
    }

    #[test]
    fn move_the_offered_breaker_then_save_a_draw_charge_when_the_grip_is_full() {
        use trace7_rules::id;
        let mut p = crate::tests::pilot::Pilot::rig(Side::Runner);
        p.game.runner.identity.id = id("muslihat_multifarious_marketeer").unwrap();
        p.game.runner.deck[0].id = id("cleaver").unwrap();
        let breaker = p.game.runner.deck[0].uid;
        p.game
            .ask(
                Side::Runner,
                Side::Runner,
                p.game.runner.identity.uid,
                Effect::OfferTopToGrip(breaker),
            )
            .unwrap();
        assert_eq!(p.step().answer, Some(true));
        assert!(p.game.runner.hand.iter().any(|c| c.uid == breaker));
        let mut tool = p.game.runner.deck.pop().unwrap();
        let uid = tool.uid;
        tool.id = id("amanuensis").unwrap();
        tool.power = 2;
        tool.faceup = true;
        p.game.rig.push(tool);
        p.until_action();
        p.game.runner.tags = 1;
        p.choose(|o| o.kind == OfferKind::RemoveTag);
        assert_eq!(p.step().answer, Some(true));
        assert_eq!(p.game.runner.hand.len(), 3);
        p.game.draw(Side::Runner, 2).unwrap();
        p.until_action();
        p.game.runner.tags = 1;
        p.choose(|o| o.kind == OfferKind::RemoveTag);
        assert_eq!(p.step().answer, Some(false));
        assert_eq!(p.game.piece(uid).unwrap().power, 1);
    }

    #[test]
    fn request_exposure_while_the_new_install_is_still_hidden() {
        use trace7_rules::id;
        let mut p = crate::tests::pilot::Pilot::rig(Side::Corp);
        p.game.runner.identity.id = id("419_amoral_scammer").unwrap();
        let mut ice = p.game.corp.deck.pop().unwrap();
        ice.id = id("ice_wall").unwrap();
        p.game.corp.hand.push(ice);
        p.choose(|o| o.id == id("ice_wall").ok() && o.server.as_deref() == Some("rd"));
        for _ in 0..12 {
            let v = p.observe();
            if v.side == Side::Runner
                && v.offers
                    .iter()
                    .any(|a| a.question == Some(trace7_rules::cards::TurnQuestion::RequestExposure))
            {
                let i = choose(&v, ARCHITECT).unwrap();
                assert_eq!(v.offers[i].answer, Some(true));
                assert_ne!(v.offers[i].id, id("ice_wall").ok());
                p.apply(p.game.actions()[i].clone());
                assert_eq!(p.game.side, Side::Corp);
                assert!(p.game.actions().contains(&Action::Answer(true)));
                return;
            }
            p.pass();
        }
        panic!("install did not offer exposure");
    }
}
