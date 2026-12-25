//! Corp prompts use the cost and target information disclosed to this seat.
//! A declined install or rez must compete against exactly the offered cards.
use super::*;
use trace7_rules::cards::{Event, RunnerEffect, Subroutine, ai::Setup, effects};

impl Seat<'_> {
    /// Price the entire faceup resource row. A spent account has no
    /// remaining income. Otherwise use replacement cost or tactical loss.
    fn resource_sweep(&self) -> i64 {
        use trace7_rules::observation::Orientation;
        self.view
            .rig
            .iter()
            .filter_map(|p| {
                let face = printed(p)?;
                if face.kind != Kind::Resource
                    || p.orientation == Some(Orientation::Facedown)
                    || !p.suppressed && rules(p)?.modifiers.contains(&Modifier::ImmuneToTrash)
                {
                    return None;
                }
                if let Some(net) = self.resource_denial(p, 0) {
                    return Some(10 * (net + 1).max(0));
                }
                let replace =
                    10 * (1 + i64::from(face.cost.unwrap_or_default()) + p.counters.credit);
                Some(replace.max(self.rig_removal_value(p).unwrap_or_default()))
            })
            .sum()
    }

    pub(super) fn tagged_board_value(&self, d: &Definition, fee: i64, clicks: i64) -> Option<i64> {
        use trace7_rules::{cards::combat::TagPayoff, observation::Orientation};
        let value = match d.tag_payoff()? {
            TagPayoff::ResourcesOrPublicity if !self.view.runner.tagged() => 0,
            TagPayoff::ResourcesOrPublicity => self.publicity_or_displacement(d).map_or_else(
                || self.resource_sweep(),
                |(publicity, removal)| publicity.min(removal),
            ),
            TagPayoff::RezIcePerTag => {
                let count = self.view.runner.effective_tags() as usize;
                // The modified fees estimate savings. Only the later
                // target menu can rule out additional rez restrictions.
                let mut fees: Vec<_> = self
                    .view
                    .servers
                    .iter()
                    .flat_map(|s| &s.ice)
                    .filter(|p| !p.rezzed && p.orientation != Some(Orientation::Faceup))
                    .map(defense::fee)
                    .collect();
                fees.sort_unstable_by(|a, b| b.cmp(a));
                10 * fees.into_iter().take(count).sum::<i64>()
            }
        };
        let net = value - 10 * (fee + clicks);
        Some(if net > 0 { (55 + net).min(125) } else { 0 })
    }

    /// Price only a direct, unconditional choice of an installed
    /// Runner card. Reuse the card's filter on exposed rig cards.
    /// The actual picker uses rig_removal_value on its legal targets.
    pub(super) fn removal_operation(&self, d: &Definition) -> Option<i64> {
        use trace7_rules::cards::{CorpEffect, Selection, selection::Destination};
        if !matches!(
            d.play,
            [Effect::Corp(CorpEffect::SelectCards(
                Selection::Installed { margin: 0 }
            ))]
        ) || !d.pay_extra.is_empty()
        {
            return None;
        }
        let target = d.target()?;
        if !matches!(target.destination, Destination::Trash)
            || target.owner != Some(trace7_rules::Side::Runner)
            || target.remote_root
        {
            return None;
        }
        Some(self.exposed_removal_value(target).unwrap_or_default())
    }

    /// The Runner chooses between two Corp benefits. An empty option
    /// can defeat the entire operation even when the other is valuable.
    pub(crate) fn publicity_or_displacement(&self, d: &Definition) -> Option<(i64, i64)> {
        use trace7_rules::cards::{
            CorpEffect, Selection, reactions::ChoiceFacts, selection::Destination,
        };
        if d.tag_payoff() == Some(trace7_rules::cards::combat::TagPayoff::ResourcesOrPublicity) {
            return (self.view.corp.bad_pub > 0).then(|| (65, self.resource_sweep()));
        }
        let target = d.target()?;
        if !matches!(target.destination, Destination::ShuffleIntoStack)
            || target.owner != Some(trace7_rules::Side::Runner)
        {
            return None;
        }
        let publicity = self.view.corp.bad_pub;
        let choice = d.optional_choice(
            Event::Played,
            ChoiceFacts {
                bad_pub: publicity.try_into().ok()?,
                runner_installed: self.rig().count(),
                available: true,
                ..Default::default()
            },
        )?;
        if choice.side != trace7_rules::Side::Runner {
            return None;
        }
        let [Effect::RemoveBadPublicity(n)] = choice.yes.instructions()? else {
            return None;
        };
        let [Effect::Corp(CorpEffect::SelectCards(Selection::Installed { margin: 0 }))] =
            choice.no.instructions()?
        else {
            return None;
        };
        let removal = self.exposed_removal_value(target).map_or(0, |v| 15 + v);
        Some((65 * publicity.min(i64::from(*n)), removal))
    }

    fn exposed_removal_value(
        &self,
        target: &trace7_rules::cards::selection::Target,
    ) -> Option<i64> {
        use trace7_rules::cards::selection::{Candidate, Destination};
        let r = &self.view.runner;
        self.rig()
            .filter_map(|p| {
                if matches!(target.destination, Destination::Trash)
                    && p.rezzed
                    && rules(p)?.modifiers.contains(&Modifier::ImmuneToTrash)
                {
                    return None;
                }
                let candidate = Candidate {
                    card: printed(p)?,
                    rezzed: p.rezzed,
                    attacked: false,
                    source: false,
                    same_print: false,
                    advanceable: false,
                    advancement: p.counters.advancement as i16,
                    can_score: false,
                    power: p.counters.power as i16,
                    faceup: true,
                    runner_faction: &r.identity?.card().faction,
                    margin: 0,
                    tags: card_tags(r.effective_tags()),
                };
                if !(target.eligible)(candidate) {
                    return None;
                }
                self.rig_removal_value(p)
            })
            .max()
    }

    fn rig_removal_value(&self, target: &Seen) -> Option<i64> {
        let id = target.id?;
        let d = definition(id)?;
        let repeated = d
            .modifiers
            .iter()
            .any(|m| matches!(m, Modifier::BlockFastScore | Modifier::ExtraBreach(..)))
            || d.ai
                .iter()
                .any(|h| matches!(h, Hint::Setup(Setup::GrowingAccess)))
            || [Event::HqAccessCount, Event::RdAccessCount]
                .into_iter()
                .flat_map(|event| effects(id, event))
                .any(|e| matches!(e, Effect::Runner(RunnerEffect::ExtraAccessPerVirus)));
        let mut value = if repeated {
            8.
        } else if d
            .modifiers
            .iter()
            .any(|m| matches!(m, Modifier::FirstBreachHq(_)))
        {
            4.
        } else {
            f64::from(id.card().cost.unwrap_or_default()) / 3.
        };
        // Empty now does not mean worthless. The next install can
        // replenish a bank, and trash also forfeits its existing balance.
        if !target.suppressed
            && effects(id, Event::EquipmentInstalled).any(|e| matches!(e, Effect::Load(1..)))
        {
            value += 2. + target.counters.credit as f64;
        }
        if d.breaker.is_some() && !target.suppressed {
            let cash = self.view.corp.credits + 2;
            for site in &self.view.servers {
                let before = self.guard(site, cash);
                let after = self.prepared_defense(
                    site,
                    cash,
                    defense::Layer::Current,
                    defense::Tools::Without(target),
                    0,
                );
                let gain = after.tax.min(10.) - before.tax.min(10.);
                value += gain * if remote(site) { 2. } else { 1. };
            }
        }
        Some((value * 10.).round() as i64)
    }

    /// A copied instruction fires afresh even if its source row has
    /// already fired or was broken. Always prefer an actual exit over a
    /// return to the same copy menu.
    fn copied_arrow(&self, row: &Row) -> i64 {
        let fx = &row.effect;
        if fx.copy_sub {
            -10
        } else if fx.damage.unwrap_or_default() > self.view.runner.hand_size as i64 {
            20
        } else if fx.safe_to_fire {
            -3
        } else if fx.end.is_some() || fx.no_steal {
            14
        } else if fx.core || fx.trash {
            12
        } else if fx.return_to_grip || fx.no_spend {
            11
        } else if fx.damage.unwrap_or_default() > 0 || fx.damage_per_tag || fx.tag {
            9
        } else if fx.self_trash {
            -2
        } else if fx.credit {
            4
        } else {
            1
        }
    }

    pub(super) fn hq_copies(&self, id: PrintId) -> usize {
        self.hand.iter().filter(|p| p.id == Some(id)).count()
    }

    /// A second attack can outlast a buyout, exhaust protection or
    /// exploit the same tag. Preserve up to two copies for that window.
    pub(super) fn saved_response(&self, id: PrintId, copies: usize) -> bool {
        copies <= 2
            && self.practice
            && self.level == ARCHITECT
            && id.card().kind == Kind::Operation
            && definition(id).is_some_and(|d| {
                d.timing.preventable_damage.is_some()
                    || single_net_hit(d)
                    || d.requires_tags()
                        && (matches!(d.play, [Effect::Damage(_, 4..)])
                            || d.tag_scaled_damage() && d.tag_cost_damage().is_none())
            })
    }

    /// A batch of discards can leave selected cards in HQ until it
    /// commits. Value only the copies still available for the next pick.
    pub(super) fn saved_hit(&self, id: PrintId, copies: usize) -> bool {
        copies <= 2
            && (self.saved_response(id, copies)
                || definition(id).is_some_and(|d| {
                    fixed_tag_hit(d) || d.tag_cost_damage().is_some_and(|n| n >= 3)
                }) && (self
                    .own
                    .is_some_and(|list| list.get(&id).is_some_and(|n| *n >= 2))
                    || self.practice
                        && self.level == ARCHITECT
                        && self.available_tag_hit(2, Some(id))))
    }

    /// Compare the fee with the Runner's cheapest visible reply:
    /// break, match the base trace, or reinstall the returned card.
    fn access_encounter(&self, a: &Offer) -> Option<i64> {
        use trace7_rules::cards::{TurnQuestion, selection::Destination};
        let v = self.view;
        let source = v.focus.as_ref()?;
        let d = rules(source)?;
        if !matches!(d.target()?.destination, Destination::Grip) {
            return None;
        }
        let replacement =
            |p: &Seen| i64::from(p.id.and_then(|id| id.card().cost).unwrap_or_default()) + 1;
        if a.kind == "select" {
            let target = self.rig().find(|p| Some(&p.uid) == a.card.as_ref())?;
            return Some(
                10 * replacement(target)
                    + self
                        .rig_removal_value(target)
                        .unwrap_or_default()
                        .clamp(0, 9),
            );
        }
        if !matches!(
            a.question,
            Some(TurnQuestion::Instruction(Effect::EncounterCopy))
        ) {
            return None;
        }
        let [Subroutine::Trace(trace)] = d.ice?.subs else {
            return None;
        };
        let fee = cost(v.offers.iter().find(|o| o.answer == Some(true))?);
        let id = source.id?;
        let ice = Seen {
            id: Some(id),
            strength: crate::runner::projected_strength(id, &v.run.as_ref()?.server, source),
            subs: trace7_rules::observation::row::printed_rows(id, None),
            ..Default::default()
        };
        let burden = self
            .rig()
            .map(replacement)
            .max()
            .unwrap_or_default()
            .min(i64::from(trace.base) - v.runner.link)
            .min(self.row_price(&ice).unwrap_or(i64::MAX));
        Some(if a.answer? == (burden > 0 && burden >= fee) {
            121
        } else {
            0
        })
    }

    /// A repeated encounter buys the passed layer, with fresh rows,
    /// without another rez, approach charge or any of the inner ice.
    fn repeat_encounter(&self, a: &Offer) -> Option<i64> {
        use trace7_rules::cards::{CorpEffect, effects_on};
        let v = self.view;
        let id = v.focus.as_ref()?.id?;
        let run = v.run.as_ref()?;
        let ice = run.ice.as_ref()?;
        if !effects_on(id, Event::FirstPassOfSubtype, Some(0), ice.id)
            .any(|e| matches!(e, Effect::Corp(CorpEffect::PayOrTrashForEncounter { .. })))
        {
            return None;
        }
        if a.kind == "select" && self.hand.iter().any(|p| Some(&p.uid) == a.card.as_ref()) {
            return Some(self.discard_from_hq(a));
        }
        let mode = a.mode.as_deref()?;
        if mode == "decline" {
            return Some(0);
        }
        if !matches!(mode, "pay" | "trash") {
            return None;
        }
        if !ice.rezzed || ice.suppressed {
            return Some(-1);
        }
        let site = self.server(&run.server);
        let mut layer = ice.clone();
        for sub in &mut layer.subs {
            sub.broken = false;
            sub.fired = false;
        }
        let guard = self.coverage_with(site, self.credits - cost(a), defense::Layer::Alone(&layer));
        let lethal = guard.damage > v.runner.hand_size as i64 && !self.flatline_blocked();
        // Use a card only for a concrete stop or substantial tax.
        // Avoid putting a prize in Archives to fund a marginal repeat.
        if mode == "trash" && !lethal && !self.hand.iter().any(|p| !agenda(p)) {
            return Some(-1);
        }
        let fee = if mode == "trash" { 2 } else { cost(a) };
        let value = if lethal || guard.stop {
            120
        } else {
            (10. * guard.tax).round() as i64
        };
        Some(if value > 0 && value >= fee * 10 {
            100 + value - 10 * fee
        } else {
            -1
        })
    }

    /// A subtype can both enable a row and unlock a cheap Runner answer.
    /// Quote the resulting layer against the visible rig, including bypasses.
    fn ice_declaration(&self, mask: u8) -> Option<i64> {
        let source = &self.view.focus.as_ref()?.uid;
        let (site, ice) = self.view.servers.iter().find_map(|site| {
            site.ice
                .iter()
                .find(|p| p.uid == *source)
                .map(|p| (site, p))
        })?;
        let mut layer = ice.clone();
        let declared = trace7_rules::cards::ice::declared_types(mask);
        let mut types: Vec<_> = declared.collect();
        for kind in trace7_rules::cards::ice::declared_types(7) {
            if ice.ice_has_type(kind) && !types.contains(&kind) {
                types.push(kind);
            }
        }
        for row in &mut layer.subs {
            row.resolve_subtype(|kind| types.contains(&kind) || ice.ice_has_type(kind));
        }
        layer.ice_types = Some(types);
        layer
            .subs
            .retain(|row| row.passage != trace7_rules::observation::row::Passage::Dormant);
        let guard = self.price_defense(site, self.credits, defense::Layer::Alone(&layer), None);
        let tax = (guard.tax * 10.).round() as i64;
        // Prefer additional penalties when the same stop remains unanswered.
        Some(1000 * i64::from(guard.stop) + tax * 4 + layer.subs.len() as i64)
    }

    pub(crate) fn corp_prompt(&self, a: &Offer) -> Option<i64> {
        if let Some(yes) = a.answer
            && let Some((take, _)) = self
                .view
                .focus
                .as_ref()
                .and_then(rules)
                .and_then(|d| self.credit_click_trade(d, self.credits))
        {
            return Some(if yes == take { 120 } else { 0 });
        }
        if let Some(trace7_rules::observation::Alternative::CorpMode(mode)) =
            a.alternative.as_deref()
        {
            use trace7_rules::cards::orders::{Rule, modes::Benefit};
            let Rule::Modes(menu) = self.view.focus.as_ref().and_then(rules)?.order_rule? else {
                return None;
            };
            let (_, benefit) = menu.rows.iter().find(|(key, _)| key.name() == *mode)?;
            if let Benefit::Labeled(_, steps) = *benefit {
                return match steps {
                    [Effect::Gain(n)] if *n > 0 => Some(90),
                    [Effect::Draw(n)] if self.safe_optional_draw(*n, 0) => {
                        let room = self.view.corp.limit - self.view.corp.hand_size as i64;
                        Some(if self.credits >= 5 && room >= i64::from(*n) {
                            100
                        } else {
                            50
                        })
                    }
                    [] => Some(0),
                    _ => None,
                };
            }
        }
        if let Some(mask) = a.ice_types {
            return self.ice_declaration(mask);
        }
        if self.level == ARCHITECT
            && let Some(value) = self.repeat_encounter(a)
        {
            return Some(value);
        }
        if self.level == ARCHITECT
            && let Some(value) = self.access_encounter(a)
        {
            return Some(value);
        }

        // The new card is the focus during installation. Resolve voluntary
        // replacements before consulting its later rez, score or encounter
        // effects, which may also offer to trash a card.
        if a.pick_purpose == Some("replace") && a.mode.as_deref() == Some("decline") {
            return Some(300);
        }
        // An extra encounter neither installs nor rezzes the ice. Compare
        // the offered physical layers against the Runner's current rig.
        if a.pick_purpose == Some("encounter") {
            let target = self
                .view
                .servers
                .iter()
                .flat_map(|site| &site.ice)
                .find(|p| Some(&p.uid) == a.card.as_ref())?;
            let site = self.server(&self.view.run.as_ref()?.server);
            return Some((10. * self.install_threat(target, site)).round() as i64);
        }
        if (a.answer == Some(false) || a.mode.as_deref() == Some("decline"))
            && self
                .view
                .offers
                .iter()
                .any(|o| o.pick_purpose == Some("encounter"))
        {
            return Some(7);
        }
        if let Some(rank) = self.opening_ice(a).or_else(|| self.free_ice_from_top(a)) {
            return Some(rank);
        }
        if let Some(rank) = self.root_answer(a) {
            return Some(rank);
        }
        if let Some(rank) = self.upgrade_answer(a) {
            return Some(rank);
        }
        if let Some(rank) = self.archive_recycling(a) {
            return Some(rank);
        }
        if let Some(rank) = self.remote_choice(a) {
            return Some(rank);
        }
        if a.kind == "select"
            && self
                .view
                .focus
                .as_ref()
                .and_then(rules)
                .is_some_and(|d| d.modifiers.contains(&Modifier::PreventBreakMarked))
            && let Some(ice) = self.view.run.as_ref().and_then(|run| run.ice.as_ref())
        {
            return Some(if a.card.as_ref() == Some(&ice.uid) {
                140
            } else {
                0
            });
        }
        if let Some(value) = self.tactical_answer(a) {
            return Some(value);
        }
        if let Some(value) = self.agenda_filter(a).or_else(|| self.hand_exchange(a)) {
            return Some(value);
        }
        if let Some(d) = self.view.focus.as_ref().and_then(rules) {
            if let Some(amount) = a.amount
                && d.first_agenda_damage(0).is_some()
            {
                return Some(110 + amount);
            }
            if self.level == ARCHITECT
                && d.triggers.iter().any(|t| {
                    matches!(
                        t.preview_key(),
                        Some(trace7_rules::cards::TurnQuestion::TrashForOperation)
                    )
                })
            {
                if let Some(yes) = a.answer {
                    let use_search = self.use_operation_tutor();
                    return Some(if yes == use_search { 165 } else { 0 });
                }
                if let Some(id) = a.id
                    && self.hq_copies(id) == 1
                    && self.saved_hit(id, 1)
                {
                    return Some(205);
                }
                if let Some(id) = a.id {
                    return self.tutor_value(id);
                }
            }
        }
        // A batch reveal pays for each selected card. Finish the
        // batch without exposing an agenda when another card will do.
        if a.kind == "select"
            && self.view.focus.as_ref().and_then(rules).is_some_and(|d| {
                use trace7_rules::cards::{CorpEffect, orders::Batch};
                matches!(
                    d.play,
                    [Effect::Corp(CorpEffect::Batch(Batch::RevealHq { .. }))]
                )
            })
        {
            return Some(if a.unselect {
                -1
            } else {
                145 - i64::from(agenda(a))
            });
        }
        if a.pick_purpose == Some("revealForCredits") {
            return Some(if a.amount.is_some_and(|n| n > 0) {
                145
            } else {
                0
            });
        }
        if a.pick_purpose == Some("predict")
            && let Some(id) = self.memory.knowledge.top()
        {
            return Some(if a.mode.as_deref() == Some(id.card().kind.name()) {
                180
            } else {
                0
            });
        }
        if let Some(value) = self
            .restore_priority(a)
            .or_else(|| self.recovery_price(a))
            .or_else(|| self.research_choice(a))
            .or_else(|| self.asset_choice(a))
        {
            return Some(value);
        }
        if let Some(yes) = a.answer
            && let Some(useful) = self
                .view
                .focus
                .as_ref()
                .and_then(|p| self.use_damage_asset(p, 0))
        {
            return Some(if yes == useful { 120 } else { 0 });
        }
        if let Some(yes) = a.answer
            && let Some(draw) = self.optional_draw(a)
        {
            return Some(if yes == draw { 120 } else { 0 });
        }
        if let Some(rank) = self.paid_lock(a).or_else(|| self.clear_one(a)) {
            return Some(rank);
        }
        if matches!(a.mode.as_deref(), Some("gain" | "action" | "decline"))
            && self
                .view
                .offers
                .iter()
                .any(|o| o.mode.as_deref() == Some("action"))
            && let Some(use_action) = self.bonus_action()
        {
            return Some(
                if a.mode.as_deref() == Some(if use_action { "action" } else { "gain" }) {
                    120
                } else {
                    0
                },
            );
        }
        if a.pick_purpose == Some("addAgenda") {
            return Some(120 + i64::from(printed(a)?.points?));
        }
        if let Some(n) = self.draw_count(a) {
            return Some(n);
        }
        if a.pick_purpose == Some("fireSub") {
            return Some(self.copied_arrow(&a.row));
        }
        if a.pick_purpose == Some("copySub") {
            let target = self
                .view
                .servers
                .iter()
                .flat_map(|s| &s.ice)
                .find(|p| p.rezzed && Some(&p.uid) == a.card.as_ref())?;
            let best = target.subs.iter().map(|row| self.copied_arrow(row)).max()?;
            // A narrower target class can end a chain of unrestricted
            // copies. The loop guard handles live grants and nested rows.
            let narrows = rules(target).and_then(|d| d.ice).is_some_and(|ice| {
                ice.subs
                    .iter()
                    .any(|row| matches!(row, Subroutine::Copy(scope) if scope.subtype().is_some()))
            });
            return Some(if best == -10 && narrows { -9 } else { best });
        }
        if a.pick_purpose == Some("install")
            && let Some(name) = a.server.as_deref()
            && let Some(focus) = &self.view.focus
            && self.overwrites_agenda(focus, self.server(name))
        {
            // The simpler tiers also receive searches while a score is pending.
            return Some(-100);
        }
        if a.pick_purpose == Some("install")
            && self.view.accessing.is_some()
            && a.server.is_some()
            && a.server == self.view.access_server
        {
            return Some(111);
        }
        if a.kind == "select"
            && a.id.is_some()
            && self.view.accessing.as_ref().and_then(Visible::print) == a.id
        {
            // A triggered encounter can recover the upgrade it just spent,
            // and reinstall it before this access completes.
            return Some(111);
        }
        if crate::visits::access_ice(self.view, a) {
            return Some(115);
        }
        if a.mode.as_deref() == Some("credit")
            && self.view.run.is_some()
            && self
                .view
                .offers
                .iter()
                .any(|o| o.mode.as_deref() == Some("draw"))
        {
            return Some(101);
        }
        if let Some(score) = self.cover_target(a) {
            return Some(score);
        }
        if a.kind == "select"
            && printed(a).is_some_and(|c| c.kind == Kind::Operation)
            && a.pick_purpose == Some("play")
            && self.operation_draw(a) == Some(0)
        {
            return Some(-1);
        }
        if a.trigger {
            let id = a.id?;
            // Demand a Runner payment before paying to end the run.
            // A refusal saves the whole stop price. Acceptance taxes
            // the retry even if a second trigger ends this attack.
            use trace7_rules::cards::ApproachOffer;
            if self.view.run.is_some()
                && effects(id, Event::ApproachServer).any(|e| {
                    matches!(
                        e.approach_offer(),
                        Some(ApproachOffer::Runner { .. } | ApproachOffer::AdvancedIce(_))
                    )
                })
            {
                return Some(135);
            }
            // Resolve a scored agenda's resources before selecting a
            // recovery or free install that can use the extra actions.
            return (agenda(a)
                && self
                    .view
                    .corp
                    .scored
                    .iter()
                    .any(|p| Some(&p.uid) == a.card.as_ref())
                && effects(id, Event::Scored)
                    .any(|e| matches!(e, Effect::GainClicks(1..) | Effect::Gain(1..))))
            .then_some(135);
        }
        if let Some(rank) = self.break_stalemate(a) {
            return Some(rank);
        }
        let source = self.view.focus.as_ref().and_then(Visible::print);
        let mode = a.mode.as_deref();
        let r = &self.view.runner;
        if let Some((preferred, take)) = source
            .and_then(definition)
            .and_then(|d| crate::income::tag_transfer(d, r.tags, r.credits))
        {
            if let Some(n) = a.amount {
                return Some(50 - (preferred - n).abs());
            }
            if let Some(mode) = mode {
                return Some(if mode == "take" && take >= 4 { 90 } else { 30 });
            }
        }
        // Preserve an agenda in HQ, but use an optional discard to
        // recycle a surplus target while retaining our defenses.
        if a.pick_purpose == Some("trash")
            && source.is_some_and(|id| {
                effects(id, Event::Scored)
                    .any(|e| matches!(e, Effect::Corp(trace7_rules::cards::CorpEffect::Recycle(_))))
            })
        {
            return Some(
                if agenda(a)
                    && self
                        .view
                        .offers
                        .iter()
                        .filter(|p| p.pick_purpose == Some("trash") && agenda(*p))
                        .count()
                        > 1
                {
                    135
                } else {
                    0
                },
            );
        }

        if a.pick_purpose == Some("moveFrom") {
            return Some(if agenda(a) { -5 } else { 150 });
        }
        if a.amount.is_some()
            && source.and_then(definition).is_some_and(|d| {
                d.tag_placement().is_some()
                    || matches!(
                        d.order_rule,
                        Some(trace7_rules::cards::orders::Rule::Transfer {
                            amount_limit: Some(_),
                            ..
                        })
                    )
            })
        {
            return a.amount;
        }
        match source
            .map(trace7_rules::cards::rule_print)
            .map(PrintId::name)
        {
            Some("posted_bounty") if a.pick_purpose == Some("forfeit") => {
                return Some(if a.answer == Some(self.lethal_after_tag()) {
                    150
                } else {
                    -1
                });
            }
            Some("shi_kyu") if a.amount.is_some() => {
                let lethal = self.view.runner.hand_size as i64 + 1;
                let reserve = if self
                    .hand
                    .iter()
                    .any(|p| p.id.is_some_and(|id| id.name() == "snare"))
                {
                    4
                } else {
                    2
                };
                let wanted = if self.credits >= lethal {
                    lethal
                } else {
                    (self.credits - reserve).max(1)
                };
                return Some(120 - (wanted - a.amount?).abs());
            }
            _ if a.pick_purpose == Some("install")
                && agenda(a)
                && self.blocks_installed_score() =>
            {
                return Some(-10);
            }
            Some("melies_u_only_the_brightest") => {
                let server = mode.filter(|name| matches!(*name, "hq" | "rd" | "archives"))?;
                let latest = self.view.run_events.iter().rev().find_map(|e| match e {
                    trace7_rules::observation::RunEvent::Outcome {
                        server,
                        success: true,
                        ..
                    } if !server.starts_with("remote") => Some(server.as_str()),
                    _ => None,
                });
                let pick = ["hq", "rd", "archives"]
                    .get(self.memory.bluff.slot())
                    .copied();
                let empty = server == "archives" && !self.view.corp.discard.iter().any(agenda);
                return Some(
                    10 * i64::from(latest == mode) + 10 * i64::from(mode == pick)
                        - 4 * self.server(server).ice.len() as i64
                        - 6 * i64::from(empty),
                );
            }
            _ => {}
        }
        if self.level == ARCHITECT
            && (a.pick_purpose == Some("trash")
                || a.card_pick
                    && self
                        .view
                        .focus
                        .as_ref()
                        .and_then(rules)
                        .and_then(|d| d.target())
                        .is_some_and(|t| {
                            matches!(
                                t.destination,
                                trace7_rules::cards::selection::Destination::ShuffleIntoStack
                            )
                        }))
            && let Some(target) = self.rig().find(|p| Some(&p.uid) == a.card.as_ref())
        {
            return self.rig_removal_value(target);
        }
        if a.id.is_some_and(|id| id.card().side.is_corp())
            && matches!(a.pick_purpose, Some("trash" | "trashHQ"))
            && self.hand.iter().any(|p| Some(&p.uid) == a.card.as_ref())
        {
            return Some(self.discard_from_hq(a));
        }
        if a.pick_purpose == Some("trash")
            && let Some(target) = self
                .view
                .servers
                .iter()
                .flat_map(|s| s.root.iter().chain(&s.ice))
                .find(|p| a.card.as_ref() == Some(&p.uid))
        {
            return Some(160 - self.hq_preservation(target.id?));
        }
        if let (Some(id), Some(mode)) = (source, mode)
            && let Some(value) = self.funded_ice_mode(id, mode)
        {
            return Some(value);
        }
        if source.map(PrintId::name) == Some("predictive_planogram") {
            let c = &self.view.corp;
            if self.level == ARCHITECT && c.deck < 5 {
                return Some(if mode == Some("gain") { 80 } else { 0 });
            }
            if matches!(mode, Some("draw-gain" | "gain-draw")) {
                return Some(120);
            }
            let draw = self.level == ARCHITECT
                && self.credits >= 7
                && self.hand.len() as i64 + 2 <= c.limit;
            return Some(if draw == (mode == Some("draw")) {
                80
            } else {
                10
            });
        }
        if matches!(mode, Some("draw" | "gain"))
            && source.and_then(definition).is_some_and(|d| {
                d.ai.iter()
                    .any(|h| matches!(h, Hint::Setup(Setup::CreditsOrCards)))
            })
        {
            // The Runner gets the benefit. Deny the immediate credits.
            return Some(if mode == Some("draw") { 30 } else { 10 });
        }
        if matches!(
            mode,
            Some("draw" | "gain" | "gain-1-click" | "draw-2-cards" | "gain-2-credits")
        ) && matches!(
            source.map(PrintId::name),
            Some("red_level_clearance" | "nbn_reality_plus" | "fully_operational")
        ) {
            let c = &self.view.corp;
            let draw = c.deck >= 5
                && self.hand.len() as i64 + 2 <= c.limit + self.remote_draw_room(source)
                && c.credits >= 6;
            return Some(if mode == Some("gain-1-click") {
                130
            } else if draw == matches!(mode, Some("draw" | "draw-2-cards")) {
                100
            } else {
                10
            });
        }
        let free_rez = || {
            source.is_some_and(|id| {
                [Event::Scored, Event::Stolen]
                    .into_iter()
                    .flat_map(|event| effects(id, event))
                    .any(|e| matches!(e, Effect::OptionalRezIce))
            })
        };
        let inward = || {
            self.view
                .run
                .as_ref()
                .and_then(|r| r.ice.as_ref())
                .and_then(rules)
                .or_else(|| source.and_then(definition))
                .and_then(|d| d.ice)
                .is_some_and(|i| {
                    i.subs
                        .iter()
                        .any(|sub| matches!(sub, Subroutine::InstallIceInward))
                })
        };
        if (mode == Some("decline") || a.answer == Some(false))
            && (free_rez()
                || inward()
                    && self
                        .view
                        .offers
                        .iter()
                        .any(|p| p.pick_purpose == Some("install")))
        {
            return Some(7);
        }
        if a.pick_purpose == Some("install")
            && !inward()
            && let Some(score) = self.subroutine_install(a)
        {
            return Some(score);
        }
        if let Some(rank) = self.optional_reward(a) {
            return Some(rank);
        }
        let card = printed(a)?;
        if a.advances_target() {
            if card.kind == Kind::Agenda {
                let target = self
                    .view
                    .servers
                    .iter()
                    .flat_map(|s| &s.root)
                    .find(|p| Some(&p.uid) == a.card.as_ref())?;
                // An expended HQ card changes handles in Archives. Re-evaluate
                // the legal recipients of its visible effect without binding
                // an intention to a different physical handle.
                if left(target) > 0
                    && !target.cannot_score
                    && !(target.installed_this_turn && self.blocks_same_turn_score(target))
                    && let Some(n) = source
                        .and_then(definition)
                        .and_then(|d| d.abilities.iter().find(|a| a.is_expend()))
                        .and_then(|a| placement_count(a.effects(), !target.installed_this_turn))
                    && left(target) <= n + self.clicks.min(self.credits)
                {
                    let wins = near_win(&self.view.corp, i64::from(card.points?));
                    return Some(if wins { 260 } else { 240 });
                }
                return Some(if left(target) > 0 { 220 } else { -10 });
            }
            return Some(if !card.side.is_corp() {
                -10
            } else if card.has_subtype("ambush") || self.pending_strength_bonus(a) == Some(true) {
                30
            } else {
                10
            });
        }
        if card.kind == Kind::Ice && a.kind == "select" {
            if source.and_then(definition).and_then(Definition::tag_payoff)
                == Some(trace7_rules::cards::combat::TagPayoff::RezIcePerTag)
            {
                let p = self
                    .view
                    .servers
                    .iter()
                    .flat_map(|s| &s.ice)
                    .find(|p| Some(&p.uid) == a.card.as_ref())?;
                return Some(if a.unselect {
                    -10
                } else {
                    50 + 10 * defense::fee(p)
                });
            }
            if free_rez() {
                return Some(50 + 10 * i64::from(card.cost.unwrap_or_default()));
            }
            if a.pick_purpose == Some("install") && inward() {
                let p = self
                    .hand
                    .iter()
                    .chain(&self.view.corp.discard)
                    .find(|p| Some(&p.uid) == a.card.as_ref())?;
                let payable = i64::from(card.cost.unwrap_or_default()) <= self.credits;
                return Some(
                    20 + 100 * i64::from(payable)
                        + (10.
                            * self.install_threat(p, self.server(&self.view.run.as_ref()?.server)))
                        .round() as i64,
                );
            }
        }
        if self.level == ARCHITECT
            && a.pick_purpose == Some("recover")
            && let Some(rank) = self.optional_recovery(a)
        {
            return Some(rank);
        }
        // An asset can grant an operation after the turn's clicks are
        // spent. Check its real draw and income against declining.
        if self.level == ARCHITECT
            && a.kind == "select"
            && !a.unselect
            && card.kind == Kind::Operation
            && source.and_then(definition).is_some_and(|d| {
                use trace7_rules::cards::{CorpEffect, Selection};
                d.abilities.iter().flat_map(|b| b.effects()).any(|e| {
                    matches!(
                        e,
                        Effect::Corp(CorpEffect::SelectCards(Selection::GrantedPlay))
                    )
                })
            })
        {
            let d = rules(a)?;
            let terms = self.operation_income(a, d);
            let net = self.remote_mode_income(d).unwrap_or(terms.credits) - cost(a);
            if terms.draw > 0
                && (self.view.corp.deck <= terms.draw || self.spends_last_turns(terms.draw))
            {
                return Some(0);
            }
            return Some(if net > 0 {
                112 + net
            } else if self.operation_draw(a).is_some_and(|v| v > 0) {
                110
            } else {
                10
            });
        }
        None
    }
}
