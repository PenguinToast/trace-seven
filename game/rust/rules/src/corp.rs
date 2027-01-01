//! Card-independent Corp click actions, paid abilities and installations.
use super::*;
use Side::{Corp, Runner};
use cards::Cost;

#[cfg(test)]
mod asset_tests;
pub(crate) mod history;
pub(crate) mod install;
mod rez;
mod rez_price;
pub(crate) use rez_price::RezPrice;
mod scoring;
pub mod temporary;
mod upgrades;
pub use install::{InstallDiscount, Replacement};

/// Keep the installed modifiers separate from the agenda's own text until
/// the total is known. A discount can already exceed the printed cost.
#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct AdvancementRequirement {
    base: i16,
    own: i16,
}

impl AdvancementRequirement {
    pub(crate) fn total(self) -> i16 {
        self.base.saturating_add(self.own).max(0)
    }

    /// Only project a change when the visible facts account for the
    /// current value of this agenda's text.
    pub fn after_change(self, before: i16, after: i16) -> Option<i16> {
        (self.own == before).then(|| Self { own: after, ..self }.total())
    }
}

impl Game {
    pub(crate) fn has_corp_continuation(&self) -> bool {
        use crate::effects::Task;
        self.queue.iter().any(|task| match task {
            Task::RevealPaid { quote, .. } | Task::CompleteRez { quote, .. } => quote.bound(),
            Task::ResolvePrevention(_) => true,
            _ => false,
        }) || !self.selected.is_empty()
            && self.prompt.as_ref().is_some_and(|prompt| {
                matches!(
                    prompt.effect,
                    Effect::Corp(cards::CorpEffect::TrashFromHand)
                )
            })
    }

    fn click_abilities(&self, p: &Piece, out: &mut Vec<Action>) {
        let Some(def) = definition(self.ability_print(p)) else {
            return;
        };
        for ability in def.abilities {
            let index = ability.id;
            let allowed = match ability.cost {
                Cost::Click(n) | Cost::ClickAndTrash(n) => n <= self.corp.clicks,
                Cost::ClickAdvance(n) => self.corp.clicks > 0 && p.advancement >= i16::from(n),
                Cost::ClickAgenda(n) => self.corp.clicks > 0 && p.agenda >= i16::from(n),
                Cost::ClickRemoveTag => self.corp.clicks > 0 && self.can_pay_tags(1),
                Cost::ClickPower(n) | Cost::ClickPowerAndTrash(n) => {
                    self.corp.clicks > 0 && p.power >= i16::from(n)
                }
                Cost::ClickThenPay(n) | Cost::ClickAndPay(n) => {
                    self.corp.clicks > 0 && self.corp.credits >= n
                }
                _ => false,
            };
            if allowed
                && ability.usable(p.id.card().side, Corp)
                && self.meets_requirements(p, ability)
            {
                out.push(Action::Ability { uid: p.uid, index });
            }
        }
    }

    pub(crate) fn corp_options(&self, out: &mut Vec<Action>) {
        let credits = self.corp.credits;
        for p in &self.corp.hand {
            let printed = p.id.card();
            if let Some(def) = definition(p.id) {
                for a in def.abilities {
                    let index = a.id;
                    if let Cost::Expend {
                        clicks,
                        credits: cost,
                    } = a.cost
                        && clicks <= self.corp.clicks
                        && cost <= credits
                        && self.meets_requirements(p, a)
                    {
                        out.push(Action::Ability { uid: p.uid, index });
                    }
                }
            }
            let uid = p.uid;
            if printed.kind == Kind::Operation {
                let cost = self.operation_cost(p.id);
                if cost <= credits && self.can_play(p.id) {
                    out.push(Action::Play { uid, cost });
                }
                continue;
            }
            self.install_options(p, out);
        }
        for p in &self.corp.discard {
            let cost = self.operation_cost(p.id);
            if cost <= credits
                && definition(p.id).is_some_and(|d| d.archive_play.is_some())
                && self.can_play(p.id)
            {
                out.push(Action::Play { uid: p.uid, cost });
            }
        }
        out.extend(
            self.advance_targets()
                .filter(|p| credits >= 1 || self.advance_funds(p.uid) >= 1)
                .map(|p| Action::Advance(p.uid)),
        );
        if self.is_tagged() {
            let (minimum, full) = self.resource_trash_prices();
            for p in &self.rig {
                if p.id.card().kind != Kind::Resource
                    || !self.resource_trashable(p)
                    || credits < minimum
                    || self.corp.hand.len() < self.resource_trash_hq(p.uid)
                {
                    continue;
                }
                out.push(Action::trash(p.uid));
                if full > minimum && credits >= full {
                    out.push(Action::Trash {
                        uid: p.uid,
                        rate: TrashRate::Full,
                    });
                }
            }
        }
        if self.corp.clicks >= 3 {
            out.push(Action::Purge);
        }
        // Printed actions follow active-player order, even when a Runner
        // card grants the Corp an action.
        for p in corp_extra::ability_sources(self).chain(
            self.rig
                .iter()
                .filter(|p| p.faceup && !self.suppressed(p.uid)),
        ) {
            self.click_abilities(p, out);
        }
    }
    fn tag_costs(&self) -> (i16, i16) {
        use crate::tags::BASE_REMOVE_COST;
        let identity = &self.corp.identity;
        definition(identity.id)
            .and_then(|d| {
                d.modifiers.iter().find_map(|m| match *m {
                    cards::Modifier::TagActionCosts {
                        remove_surcharge,
                        reverse_trash_discount,
                    } if !self.suppressed(identity.uid) => Some(if identity.face == 0 {
                        (BASE_REMOVE_COST + remove_surcharge, 0)
                    } else {
                        (BASE_REMOVE_COST, reverse_trash_discount)
                    }),
                    _ => None,
                })
            })
            .unwrap_or((BASE_REMOVE_COST, 0))
    }

    pub fn remove_tag_price(&self) -> i16 {
        self.tag_costs().0
    }

    pub fn trash_resource_price(&self) -> i16 {
        self.resource_trash_prices().0
    }

    pub(crate) fn resource_trash_prices(&self) -> (i16, i16) {
        let full = 2 + runner::bonuses(self)
            .filter_map(|m| match m {
                cards::Modifier::ResourceTrashCredits(n) => Some(n),
                _ => None,
            })
            .sum::<i16>();
        let discount = self.tag_costs().1;
        ((full - discount).max(0), full)
    }

    pub fn resource_trashable(&self, p: &Piece) -> bool {
        // A facedown installation has no printed type. Neither its name
        // nor a type-specific target offer is public to the Corp.
        if !p.faceup {
            return false;
        }
        !self
            .live_text(p)
            .is_some_and(|d| d.modifiers.contains(&cards::Modifier::LastResourceOnly))
            || !self.rig.iter().any(|other| {
                other.uid != p.uid && other.faceup && other.id.card().kind == Kind::Resource
            })
    }

    /// The click has already been spent at a funding prompt. Only the
    /// installed copy and permission to advance it still need checking.
    pub(crate) fn advance_targets(&self) -> impl Iterator<Item = &Piece> {
        self.corp_targets().filter(|p| {
            !self.turn_effects.advance_blocked && self.advanceable(p) && self.can_advance_now(p)
        })
    }

    /// Restrictions on the basic advance action don't block counter placement.
    pub fn can_advance_now(&self, p: &Piece) -> bool {
        self.advancement_blocked != Some(self.serial)
            && !self.live_text(p).is_some_and(|d| {
                d.modifiers.iter().any(
                    |m| matches!(m, cards::Modifier::AdvanceAtPoints(n) if self.corp.points < *n),
                )
            })
    }

    /// Agendas can be advanced by rule. Other cards need the ability
    /// granting that permission on this particular copy.
    pub fn advanceable(&self, p: &Piece) -> bool {
        p.id.card().kind == Kind::Agenda
            || self.live_text(p).is_some_and(|d| d.advanceable(p.rezzed))
    }
    pub fn requirement(&self, p: &Piece) -> i16 {
        self.requirement_parts(p).0
    }
    /// Total and the contribution of the agenda's own printed text.
    pub fn requirement_parts(&self, p: &Piece) -> (i16, i16) {
        let cost = self.advancement_requirement(p);
        (cost.total(), cost.own)
    }
    pub(crate) fn advancement_requirement(&self, p: &Piece) -> AdvancementRequirement {
        let base = p.id.card().advancement.unwrap_or_default();
        let Some(rule) = definition(p.id) else {
            return AdvancementRequirement { base, own: 0 };
        };
        let own = rule.requirement.map_or(0, |f| {
            let mut stats = self.stats();
            stats.bad_pub = self.effective_bad_pub();
            f(stats)
        });
        let mut adjustment = 0;
        if p.id.card().kind == Kind::Agenda {
            for m in runner::bonuses(self) {
                if let cards::Modifier::AgendaRequirement(n) = m {
                    adjustment += n;
                }
            }
        }
        if let Some(change) = definition(self.corp.identity.id).and_then(|d| d.agenda_requirement)
            && !self.suppressed(self.corp.identity.uid)
        {
            adjustment += change(p.id.card());
        }
        for modifier in self.current_modifiers() {
            if let cards::Modifier::RequirementPerCorpCopy(n) = modifier {
                adjustment += n * self.corp.scored.iter().filter(|c| c.id == p.id).count() as i16;
            }
        }
        if self.heist.is_some() {
            adjustment += crate::heist::systems::advancement(self, p.uid);
        }
        for m in self.local_modifiers(p, false) {
            if let cards::Modifier::AdvancementHere(n) = m {
                adjustment += n;
            }
        }
        for program in self.rig.iter().filter(|card| card.faceup) {
            if let Some(text) = self.live_text(program) {
                for modifier in text.modifiers {
                    if let cards::Modifier::AdvancementAtVirus { count, bonus } = *modifier
                        && self.viruses(program) >= count
                    {
                        adjustment += bonus;
                    }
                }
            }
        }
        for modifier in rule.modifiers {
            if let cards::Modifier::OtherAdvanceDiscount {
                threshold,
                discount,
            } = *modifier
                && self
                    .servers
                    .iter()
                    .flat_map(|s| s.root.iter().chain(&s.ice))
                    .any(|q| p.uid != q.uid && q.advancement >= threshold)
            {
                adjustment -= discount;
            }
            if let cards::Modifier::RequirementPerScoredCopy(n) = modifier {
                let copies = self
                    .corp
                    .scored
                    .iter()
                    .chain(&self.runner.scored)
                    .filter(|c| c.id == p.id)
                    .count();
                adjustment += *n * copies as i16;
            }
        }
        AdvancementRequirement {
            base: base.saturating_add(adjustment),
            own,
        }
    }

    pub(crate) fn corp_paid(&self, out: &mut Vec<Action>) {
        use run::Window::{ApproachIce, Displaced, EncounterIce, Movement};

        // Installed-card choices follow server order before the paid abilities.
        // This also sets the tie-breaking order for equally ranked choices.
        if let Some(run) = self.run.as_ref().filter(|_| self.phase == Phase::Run) {
            if !matches!(run.phase, Movement | EncounterIce | Displaced) {
                let ice = (run.phase == ApproachIce && !run.displaced())
                    .then_some(run.ice)
                    .flatten();
                self.rez_options(out, ice);
            }
        } else {
            let scoring =
                self.active == Corp && self.phase != Phase::End && !self.scoring_blocked();
            self.installed_options(out, None, scoring);
        }
        corp_extra::paid_options(self, out);
    }
    pub(crate) fn ice_rez_budget(&self) -> Option<usize> {
        self.run
            .as_ref()?
            .run_effects()
            .ice_rezzes_left
            .map(usize::from)
    }

    pub(crate) fn ice_rez_available(&self, reserved: usize) -> bool {
        self.ice_rez_budget().is_none_or(|left| left > reserved)
    }

    pub(crate) fn rez_options(&self, out: &mut Vec<Action>, approached: Option<Uid>) {
        self.installed_options(out, approached, false);
    }

    fn installed_options(&self, out: &mut Vec<Action>, approached: Option<Uid>, scoring: bool) {
        for p in self
            .servers
            .iter()
            .flat_map(|s| s.ice.iter().chain(&s.root))
        {
            if (p.id.card().kind != Kind::Ice
                || approached == Some(p.uid)
                || (!p.rezzed
                    && definition(p.id).is_some_and(|d| d.timing.local_rez)
                    && !self.suppressed(p.uid)
                    && self
                        .run
                        .as_ref()
                        .and_then(|r| self.server(&r.server))
                        .is_some_and(|s| s.ice.iter().any(|ice| ice.uid == p.uid))))
                && let Some(cost) = self.discounted_rez_cost(p, 0)
            {
                out.push(Action::Rez { uid: p.uid, cost });
            }
            if scoring
                && p.id.card().kind == Kind::Agenda
                && p.advancement >= self.requirement(p)
                && self.score_unlocked(p)
            {
                out.push(Action::Score(p.uid));
            }
        }
    }
    /// An uninstalled encounter face has active subroutines (CR 9.1.8h),
    /// but only an installed Corp card can be rezzed (CR 8.1.1, 8.1.3).
    pub fn can_derez(&self, uid: Uid) -> bool {
        self.corp_targets()
            .any(|p| p.uid == uid && p.rezzed && !self.fixed_installation(p))
    }

    pub(crate) fn derez(&mut self, uid: Uid) -> Result<()> {
        self.derez_by(Corp, uid)
    }

    pub(crate) fn derez_by(&mut self, actor: Side, uid: Uid) -> Result<()> {
        self.mark_derezzed(actor, uid)?;
        runner::derezzed(self, uid, actor == Side::Runner)
    }

    pub(crate) fn mark_derezzed(&mut self, actor: Side, uid: Uid) -> Result<()> {
        self.resolve_derez(actor, uid, None)
    }

    pub(crate) fn resolve_derez(
        &mut self,
        actor: Side,
        uid: Uid,
        lock: Option<Source>,
    ) -> Result<()> {
        if !self.can_derez(uid) {
            return Err("Missing derez target");
        }
        let p = self.piece_mut(uid).ok_or("Missing derez target")?;
        p.rezzed = false;
        p.faceup = false;
        p.remember_installation();
        let card = Source::from(&*p);
        self.lose_observer(card, crate::triggers::Loss::Derezzed);
        if let Some(source) = lock {
            self.turn_effects.printed_ice_locks.push(source);
        }
        let receipt = self.record_occurrence(Occurrence::Derezzed {
            card,
            by: actor,
            lock,
        });
        self.resolved_by(receipt);
        if card.print.card().kind == Kind::Ice
            && let Some(run) = &mut self.run
        {
            run.run_effects_mut().derezzed_ice = true;
        }
        self.prefix_order.retain(|&p| p != uid);
        self.rez_marks.retain(|&(source, _)| source != uid);
        self.ice_types.retain(|&(source, _)| source != uid);
        Ok(())
    }

    fn check_rez_target(&self, uid: Uid) -> Result<()> {
        if self.rez_locked(uid) {
            return Err("The Corp can’t score or rez this card this turn.");
        }
        if !self.ice_rez_available(0)
            && self
                .piece(uid)
                .is_some_and(|p| p.id.card().kind == Kind::Ice)
        {
            return Err("Cannot rez");
        }
        Ok(())
    }

    /// Ignore all costs. Neither taxes nor discounts apply to the receipt.
    /// A priced rez that happens to cost zero still goes through payment.
    pub(crate) fn rez_free(&mut self, uid: Uid) -> Result<()> {
        self.check_rez_target(uid)?;
        self.complete_rez(uid, 0)
    }

    pub fn rez(&mut self, uid: Uid, cost: i16) -> Result<()> {
        self.check_rez_target(uid)?;
        crate::pay::corp::Bill::Rez(uid, None).pay(self, cost)
    }

    pub(crate) fn complete_rez(&mut self, uid: Uid, paid: i16) -> Result<()> {
        self.complete_quoted_rez(uid, paid, RezPrice::default())
    }

    pub(crate) fn complete_quoted_rez(
        &mut self,
        uid: Uid,
        paid: i16,
        mut quote: RezPrice,
    ) -> Result<()> {
        if let Some(agenda) = quote.forfeit.take() {
            self.queue.push(crate::effects::Task::RevealPaid {
                source: uid,
                paid,
                quote: Box::new(quote),
                random_trash: false,
            });
            return self.forfeit(agenda);
        }
        let first = !self.runner_state.this_turn.rezzed_ice.any();
        let caller = self.boundary();
        let (kind, receipt) = self.activate_quoted(uid, paid, quote)?;
        let pending_loss = self
            .queue
            .iter()
            .skip(caller.depth())
            .any(|task| matches!(task, crate::effects::Task::TrashDestination(_)));
        let observers = self.boundary();
        let ice = kind == Kind::Ice;
        if ice
            && self
                .run
                .as_ref()
                .is_some_and(|r| r.phase == crate::run::Window::ApproachIce && r.ice == Some(uid))
            && self.matches_trigger(&self.runner.identity, Event::EncounterAfterRez)
            && let Some(r) = &mut self.run
            && !r.rezzed_on_approach.contains(&uid)
        {
            r.rezzed_on_approach.push(uid);
        }
        if ice {
            crate::heist::systems::ice_rezzed(self)?;
        }
        self.simultaneous(
            |g| g.during_event(receipt, |g| g.rez_triggers(uid, ice && first)),
            |g| {
                if ice {
                    runner::ice_rezzed(g, uid, first)
                } else {
                    runner::notify_on(g, Event::RootRezzed, Some(uid))
                }
            },
        )?;
        // Uniqueness can interrupt on a hosted card's destination. Match
        // the rez now, but finish that loss before either seat responds.
        if pending_loss {
            caller.defer_since(self, observers);
        }
        Ok(())
    }

    /// Make the copy active and enforce uniqueness before reactions.
    pub(crate) fn activate(
        &mut self,
        uid: Uid,
        paid: i16,
    ) -> Result<(Kind, Option<crate::EventRef>)> {
        self.activate_quoted(uid, paid, RezPrice::default())
    }

    fn activate_quoted(
        &mut self,
        uid: Uid,
        paid: i16,
        quote: RezPrice,
    ) -> Result<(Kind, Option<crate::EventRef>)> {
        let p = self.piece_mut(uid).ok_or("Unknown card")?;
        if p.rezzed {
            return Err("Already rezzed");
        }
        p.rezzed = true;
        let print = p.id;
        let card = Source::from(&*p);
        self.disclose();
        let receipt = self.record_occurrence(Occurrence::Rezzed { card, paid });
        if paid > 0 {
            self.settle_payment(crate::PaymentReason::Rez(card), receipt);
        }
        self.resolved_by(receipt);
        quote.record(self, receipt, print.card().cost.unwrap_or_default(), paid);
        if definition(print).is_some_and(|d| {
            d.modifiers
                .iter()
                .any(|m| matches!(m, cards::Modifier::RunnerPointTax(_)))
        }) {
            self.refresh_runner_points()?;
        }
        self.register_prefix(uid, print);
        if definition(print)
            .is_some_and(|d| d.modifiers.contains(&cards::Modifier::LimitOtherAccess))
        {
            self.snapshot_breach_limit();
        }
        self.during_event(receipt, |g| crate::pay::corp::refill_rezzed(g, uid));
        if print.card().kind == Kind::Ice {
            self.runner_state.this_turn.rezzed_ice.record(uid);
            if let Some(window) = &mut self.run {
                let run = window.run_effects_mut();
                if !run.rezzed_ice.contains(&uid) {
                    run.rezzed_ice.push(uid);
                }
                if let Some(remaining) = &mut run.ice_rezzes_left {
                    *remaining = remaining.checked_sub(1).ok_or("Cannot rez")?;
                }
            }
        }
        if print.card().unique {
            let older: Vec<_> = self
                .installed()
                .filter(|p| p.id == print && p.rezzed && p.uid != uid)
                .map(|p| p.uid)
                .collect();
            for id in older {
                self.trash(id)?;
            }
        }
        Ok((print.card().kind, receipt))
    }

    pub(crate) fn first_identity_trigger(
        &mut self,
        event: Event,
        subject: Option<Uid>,
    ) -> Result<()> {
        if let Some(uid) = self.claim_identity_occurrence(Corp, event, subject) {
            self.trigger_on(uid, event, subject)?;
        }
        Ok(())
    }

    fn foreign_print(&self, id: PrintId) -> bool {
        let faction = id.card().faction.as_str();
        faction.starts_with("neutral") || faction != self.corp.identity.id.card().faction
    }

    pub(crate) fn foreign_corp_card(&mut self, id: PrintId) -> Result<()> {
        if self.foreign_print(id) {
            self.trigger_rezzed_roots(Event::ForeignCorpCard)?;
        }
        Ok(())
    }

    pub fn steal(&mut self, uid: Uid) -> Result<()> {
        self.award(uid, Runner)
    }
    /// Whether an installed agenda could score if its advancement requirement
    /// were satisfied. Ignore progress, but honor all scoring restrictions.
    pub fn may_score_installed(&self, p: &Piece) -> bool {
        p.id.card().kind == Kind::Agenda
            && self
                .servers
                .iter()
                .any(|s| s.root.iter().any(|q| q.uid == p.uid))
            && !self.scoring_blocked()
            && self.score_unlocked(p)
    }

    fn score_unlocked(&self, p: &Piece) -> bool {
        !self.cannot_score(p.uid)
            && self.score_restriction(p).is_none()
            && !(p.installed == self.serial
                && definition(p.id).is_some_and(|d| {
                    d.modifiers
                        .contains(&cards::Modifier::CannotScoreOnInstallTurn)
                }))
    }

    pub fn score_restriction(&self, p: &Piece) -> Option<&'static str> {
        if self.install_locked(p.uid) {
            return Some("The Corp can’t score or rez this card this turn.");
        }
        if p.installed == self.serial
            && (crate::runner::bonuses(self).any(|m| m == cards::Modifier::BlockFastScore)
                || definition(self.corp.identity.id)
                    .and_then(|d| d.block_fast_score)
                    .is_some_and(|blocked| {
                        blocked(p.id.card()) && !self.suppressed(self.corp.identity.uid)
                    }))
        {
            return Some("Installed this turn.");
        }
        match definition(p.id)?.scoring?.cost_restriction? {
            cards::behavior::ScoreCost::InstalledTarget { unavailable } => {
                (!corp_extra::selection::has_target(self, p)).then_some(unavailable)
            }
        }
    }

    /// Additional costs may install new observers. They can see the completed
    /// score, but cannot retroactively change its declaration.
    fn declare_score(&mut self, uid: Uid, cost: Option<cards::Selection>) -> Result<()> {
        let agenda = Source::from(self.piece(uid).ok_or("Missing agenda")?);
        let caller = self.boundary();
        runner::notify_on(self, Event::BeforeScore, Some(uid))?;
        caller.finish(
            self,
            (agenda, cost),
            |(agenda, cost), g| g.after_score_declaration(agenda, cost),
            |(agenda, cost)| crate::effects::Task::AfterScoreDeclaration { agenda, cost },
        )
    }

    pub(crate) fn after_score_declaration(
        &mut self,
        agenda: Source,
        cost: Option<cards::Selection>,
    ) -> Result<()> {
        if self
            .piece(agenda.uid)
            .is_none_or(|p| p.handle != agenda.handle)
        {
            return Ok(());
        }
        if let Some(cost) = cost {
            self.queue.push(crate::effects::Task::CompleteScore(agenda));
            return corp_extra::selection::apply(self, agenda.uid, None, cost);
        }
        self.finish_award(agenda.uid, Corp)
    }

    pub(crate) fn complete_score(&mut self, agenda: Source) -> Result<()> {
        // Losing a discount or overwriting the agenda can invalidate a
        // declaration. Never ask for its already-paid cost a second time.
        if self.servers.iter().flat_map(|s| &s.root).any(|p| {
            p.uid == agenda.uid && p.handle == agenda.handle && p.advancement >= self.requirement(p)
        }) {
            self.finish_award(agenda.uid, Corp)?;
        }
        Ok(())
    }

    pub(crate) fn award(&mut self, uid: Uid, seat: Side) -> Result<()> {
        if seat == Corp {
            return self.declare_score(uid, None);
        }
        self.finish_award(uid, seat)
    }

    pub(crate) fn finish_award(&mut self, uid: Uid, seat: Side) -> Result<()> {
        if self.mission.is_some() {
            self.defer_mission();
            if seat == Corp {
                self.mission_score(uid);
            }
        }
        // Local reactions follow the agenda's original zone, including central
        // cards stolen outside a run or while breaching another server.
        let from = self.location_before_move(uid);
        let server = from.origin(Corp);
        let origin = server.and_then(|id| self.servers.iter().position(|site| site.id == id));
        let installed = matches!(from, Location::Installed(_));
        let suppressed = self.suppressed(uid);
        let from_archives = from == Location::Discard;
        let waited = seat == Corp
            && self
                .piece(uid)
                .is_some_and(|p| p.installed != self.serial && p.advanced != self.serial);
        let excess = self
            .piece(uid)
            .filter(|p| seat == Corp && p.advancement > 0)
            .map_or(0, |p| (p.advancement - self.requirement(p)).max(0));
        if installed {
            self.trash_hosted(uid)?;
        }
        let mut agenda = self.take(uid)?;
        if seat == Corp && installed && !agenda.rezzed && !agenda.faceup {
            self.disclose();
        }
        let points = agenda.id.card().points.ok_or("Expected agenda")?;
        let solved = self.collected_for_puzzle(seat, agenda.id, server);
        if seat == Corp {
            self.this_turn.scored_older_agenda |= agenda.installed < self.serial;
            agenda.scored_advancement = agenda.advancement;
            agenda.scored_excess = excess;
        }
        agenda.faceup = true;
        let first_steal = seat == Runner && !std::mem::replace(&mut self.this_turn.stole, true);
        let movement = self.award_agenda(agenda, seat, from, suppressed)?;
        if seat == Runner && !from_archives {
            self.this_turn.stolen_outside_archives = true;
        }
        let unblank = seat == Corp && self.identity_suppressor(Corp).is_some();
        self.expire_current(seat.other())?;
        if let Some(raid) = &mut self.heist {
            raid.agenda(uid, seat);
        }
        if solved {
            self.solve(seat, movement);
            return Ok(());
        }
        if self.has_winning_score(seat) {
            self.win(seat, "points");
            return Ok(());
        }
        if seat == Corp {
            self.this_turn.scored_points += points;
            let first = !self.this_turn.scored && !self.this_turn.stole;
            self.this_turn.scored = true;
            return self.during_event(movement, |g| {
                if unblank && let Some(limit) = g.restored_limit() {
                    g.queue.push(crate::effects::Task::ResumeScore {
                        agenda: uid,
                        origin: origin.map(|i| g.servers[i].id.clone()),
                        first,
                        waited,
                    });
                    return g.ask(
                        Corp,
                        Corp,
                        g.corp.identity.uid,
                        crate::Effect::KeepRemotes(limit),
                    );
                }
                corp_extra::score_reactions(g, uid, origin, first, waited)
            });
        }
        // Punishment for a steal uses the printed value, independently
        // of point modifiers while the card is in a score area.
        self.this_turn.stolen_points += points;
        self.during_event(movement, |g| {
            corp_extra::steal_reactions(g, uid, origin, first_steal, suppressed)?;
            crate::heist::systems::collected(g, first_steal)
        })
    }
    pub(crate) fn complete_advance(&mut self, uid: Uid) -> Result<()> {
        self.complete_advance_with(uid, None)
    }

    pub(crate) fn complete_advance_with(
        &mut self,
        uid: Uid,
        paid: Option<crate::EventRef>,
    ) -> Result<()> {
        let turn = self.serial;
        self.piece_mut(uid)
            .ok_or("Missing advancement target")?
            .advanced = turn;
        self.place_from(
            uid,
            1,
            paid.map_or(upgrades::Placement::Effect, upgrades::Placement::Paid),
        )?;
        // One advancement creates one Corp reaction window. Schedule the
        // opposing current beneath it, so that neither an order decision
        // nor a nested effect can make the Runner resolve first.
        self.trigger_current(Runner, Event::Advanced)?;
        let target = self.piece(uid).ok_or("Missing advancement target")?;
        let mut instructions = Vec::new();
        if target.advancement == 1 {
            instructions.extend(self.instruction_on(
                &self.corp.identity,
                Event::AdvancedFromZero,
                target,
            ));
        }
        if let Some(site) = self
            .servers
            .iter()
            .find(|s| s.ice.iter().chain(&s.root).any(|p| p.uid == uid))
        {
            for p in site.ice.iter().chain(&site.root) {
                if p.uid == uid {
                    instructions.extend(self.instruction_on(p, Event::Advanced, target));
                }
                if p.rezzed && p.used != Some(turn) {
                    instructions.extend(self.instruction_on(p, Event::FirstAdvanceHere, target));
                }
            }
        }
        instructions.extend(
            self.operations_on(uid)
                .filter_map(|p| self.instruction_on(p, Event::Advanced, target)),
        );
        for instruction in &instructions {
            if instruction.event == Event::FirstAdvanceHere {
                self.piece_mut(instruction.source)
                    .ok_or("Missing advancement source")?
                    .used = Some(turn);
            }
        }
        self.queue_instructions(Event::Advanced, Some(uid), instructions);
        self.after_action()
    }

    /// Keep the instructions from this activation even if the source
    /// leaves play. Reactions to the cost resolve before those instructions.
    pub(crate) fn trash_for_corp_ability(
        &mut self,
        uid: Uid,
        effects: &[Effect],
        price: crate::resolution::cost::Cost<impl FnOnce(&mut Game) -> Result<()>>,
    ) -> Result<()> {
        price.finish_with(self, |g, caller| {
            caller.defer_effects(g, |g| g.effects(Corp, uid, effects))?;
            g.trash_corp_cost(uid)
        })
    }

    pub(crate) fn corp_apply(&mut self, a: Action) -> Result<()> {
        match a {
            Action::Rez { uid, cost } => return self.begin_rez(uid, cost),
            Action::Score(uid) => {
                let p = self.piece(uid).ok_or("Missing agenda")?;
                let cost = definition(p.id)
                    .and_then(|d| d.scoring?.cost_restriction)
                    .map(|cost| cost.selection());
                return self.declare_score(uid, cost);
            }
            Action::Install {
                uid,
                server: Some(server),
                cost,
            } => {
                self.spend(Corp, 1)?;
                return self.install_corp(uid, server, cost);
            }
            Action::Advance(uid) => {
                self.spend(Corp, 1)?;
                return crate::pay::corp::Bill::Advance(uid).pay(self, 1);
            }
            Action::Play { uid, cost } => {
                let played = crate::Source::from(self.piece(uid).ok_or("Missing operation")?);
                let id = played.print;
                let replay = self.corp.discard.iter().any(|p| p.uid == uid);
                if replay {
                    self.spend_replay(Corp, self.play_clicks(id))?;
                } else {
                    self.spend(Corp, self.play_clicks(id))?;
                }
                if definition(id).is_some_and(|d| d.variable_play_cost()) {
                    crate::pay::play(self, played, cost)?;
                    self.after_action()?;
                    return corp_extra::orders::choose_amount(self, uid);
                }
                let card = self.take(uid)?;
                crate::pay::play(self, played, cost)?;
                if replay {
                    definition(id)
                        .and_then(|d| d.archive_play)
                        .ok_or("Cannot play this operation from Archives")?;
                    self.play_with_costs(
                        card,
                        Some(cards::Removal::Cleanup),
                        false,
                        crate::Location::Discard,
                    )?;
                } else {
                    self.play_card(card)?;
                }
            }
            Action::Ability { uid, index } if corp_extra::is_paid(self, uid, index) => {
                return corp_extra::paid(self, uid, index);
            }
            Action::Ability { uid, index } => {
                let p = self.piece(uid).ok_or("Missing ability")?;
                let id = p.id;
                let a = self
                    .printed_ability(p, index)
                    .ok_or("Unknown ability")?
                    .ability;
                let cash_out = a.cash_out_effect(self.ability_counters(p));
                let effects = if cash_out.is_some() {
                    cash_out.as_slice()
                } else {
                    a.effects()
                };
                // A repeatable click on the same copy does not spend a
                // separate once-per-turn ability.
                if a.mark_on_activation() {
                    self.piece_mut(uid).ok_or("Missing ability source")?.used = Some(self.serial);
                }
                use crate::resolution::cost::debit;
                let clicks = a.cost.clicks().ok_or("Invalid Corp cost")?;
                let action = debit(|g| g.spend(Corp, clicks));
                let caller = match a.cost {
                    Cost::ClickAdvance(n) => action
                        .and(debit(|g| g.spend_advancement(uid, n)))
                        .pay(self)?,
                    Cost::ClickAgenda(n) => {
                        action.and(debit(|g| g.spend_agenda(uid, n))).pay(self)?
                    }
                    Cost::ClickRemoveTag => {
                        action.finish_with(self, |g, caller| {
                            caller.defer_effects(g, |g| g.effects(Corp, uid, effects))?;
                            g.pay_tags(Corp, 1, None)
                        })?;
                        return self.after_action();
                    }
                    Cost::ClickAndTrash(_) => {
                        self.trash_for_corp_ability(uid, effects, action)?;
                        return self.after_action();
                    }
                    Cost::ClickPower(n) | Cost::ClickPowerAndTrash(n) => {
                        let price = action.and(debit(|g| g.spend_power(uid, n)));
                        if a.cost.trashes_self() {
                            self.trash_for_corp_ability(uid, effects, price)?;
                            return self.after_action();
                        }
                        price.pay(self)?
                    }
                    // Swapping ice commits the clicks at selection. The
                    // following instruction still belongs to this activation.
                    Cost::Click(count) if a.swaps_ice() => {
                        let order = trace7_cards::Orders::SwapIce(Some(count));
                        self.effects(Corp, uid, &[Effect::Corp(cards::CorpEffect::Orders(order))])?;
                        self.boundary()
                    }
                    // ClickThenPay's later instruction owns its own bill.
                    Cost::Click(_) | Cost::ClickThenPay(_) => action.pay(self)?,
                    Cost::ClickAndPay(n) | Cost::Expend { credits: n, .. } => {
                        let price = action.and(debit(|g| {
                            g.pay_pool(Corp, n, crate::PaymentReason::Activation)
                                .map(drop)
                        }));
                        if matches!(a.cost, Cost::Expend { .. }) {
                            price.finish_with(self, |g, caller| {
                                // Bind the invocation before the card leaves HQ.
                                caller.defer_effects(g, |g| {
                                    g.trigger_on(
                                        g.corp.identity.uid,
                                        Event::OperationOrExpend,
                                        Some(uid),
                                    )?;
                                    g.corp_reveal(id, Some(crate::Location::Hand));
                                    g.effects(Corp, uid, effects)
                                })?;
                                g.trash_revealed_cost(Corp, uid)
                            })?;
                            return self.after_action();
                        }
                        price.pay(self)?
                    }
                    _ => return Err("Invalid Corp cost"),
                };
                caller.defer_effects(self, |g| g.effects(Corp, uid, effects))?;
            }
            Action::Purge => self.purge_for(3)?,
            Action::Trash { uid, .. } => {
                let quote = self.action_terms(&a);
                let count = quote.trash_from_hq().unwrap_or_default();
                if self.corp.hand.len() < count {
                    return Err("Not enough cards in HQ");
                }
                let target = crate::Source::from(self.piece(uid).ok_or("Missing resource")?);
                self.start_rule(crate::Rule::TrashResource {
                    target,
                    hq: u16::try_from(count).map_err(|_| "Too many HQ costs")?,
                });
                self.spend(Corp, 1)?;
                let cost = quote.credits.ok_or("Missing resource trash quote")?;
                let payment = if cost == 0 {
                    // A discounted action still spends its click, but has no
                    // credit transaction to carry the payment announcement.
                    self.record_occurrence(crate::Occurrence::Clicks {
                        side: Corp,
                        amount: -1,
                        spent: true,
                    })
                } else {
                    self.pay_pool(Corp, cost, crate::PaymentReason::Cost)?
                };
                if let (Some(cost), Some(payment), Some(activity)) =
                    (quote.hq_cost, payment, &mut self.activity)
                {
                    activity
                        .modifiers
                        .extend(cost.parts.into_iter().map(|(source, count)| {
                            crate::ModifierChange::TrashFromHand {
                                receipt: payment.id,
                                source,
                                count,
                            }
                        }));
                }
                // One required physical pick per component preserves the
                // existing signed actions and saves. Commit the selected
                // cards as one HQ loss before attempting the target.
                self.during_event(payment, |g| {
                    for i in 0..=count {
                        g.queue.push(crate::effects::Task::Apply {
                            sibling: None,
                            owner: Corp,
                            source: uid,
                            subject: None,
                            event: None,
                            effect: if i == 0 {
                                Effect::TrashSelf
                            } else {
                                Effect::Corp(cards::CorpEffect::TrashFromHand)
                            },
                        });
                    }
                });
            }
            _ => return Err("Unexpected Corp choice"),
        }
        self.after_action()
    }
}
