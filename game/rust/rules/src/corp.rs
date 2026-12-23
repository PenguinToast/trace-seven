//! Card-independent Corp click actions, paid abilities and installations.
use super::*;
use Side::{Corp, Runner};
use cards::Cost;

#[cfg(test)]
mod asset_tests;
pub(crate) mod history;
pub(crate) mod install;
mod rez;
mod scoring;
pub mod temporary;
mod upgrades;
pub use install::{InstallDiscount, Replacement};

impl Game {
    fn click_abilities(&self, p: &Piece, out: &mut Vec<Action>) {
        let Some(def) = definition(p.id) else { return };
        for ability in def.abilities {
            let index = ability.id;
            let allowed = match ability.cost {
                Cost::Click(n) | Cost::ClickAndTrash(n) => n <= self.corp.clicks,
                Cost::ClickAdvance(n) => self.corp.clicks > 0 && p.advancement >= i16::from(n),
                Cost::ClickAgenda(n) => self.corp.clicks > 0 && p.agenda >= i16::from(n),
                Cost::ClickRemoveTag => self.corp.clicks > 0 && self.runner.tags > 0,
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
        let installed = || {
            self.servers
                .iter()
                .flat_map(|s| s.root.iter().chain(&s.ice))
        };
        if !self.advance_blocked {
            out.extend(
                installed()
                    .filter(|p| {
                        self.advanceable(p)
                            && self.can_advance_now(p)
                            && (credits >= 1 || self.advance_funds(p.uid) >= 1)
                    })
                    .map(|p| Action::Advance(p.uid)),
            );
        }
        if self.is_tagged() {
            out.extend(
                self.rig
                    .iter()
                    .filter(|p| {
                        p.id.card().kind == Kind::Resource
                            && self.resource_trashable(p)
                            && credits >= self.trash_resource_price()
                            && self.corp.hand.len() >= self.resource_trash_hq(p.uid)
                    })
                    .map(|p| Action::Trash(p.uid)),
            );
        }
        if self.corp.clicks >= 3 {
            out.push(Action::Purge);
        }
        self.click_abilities(&self.corp.identity, out);
        for p in self
            .rig
            .iter()
            .filter(|p| p.faceup && !self.suppressed(p.uid))
        {
            self.click_abilities(p, out);
        }
        for p in installed()
            .filter(|p| p.rezzed)
            .chain(self.scored_sources())
        {
            self.click_abilities(p, out);
        }
    }
    fn tag_costs(&self) -> (i16, i16) {
        let identity = &self.corp.identity;
        definition(identity.id)
            .and_then(|d| {
                d.modifiers.iter().find_map(|m| match *m {
                    cards::Modifier::TagActionCosts {
                        remove_surcharge,
                        reverse_trash_discount,
                    } if !self.suppressed(identity.uid) => Some(if identity.face == 0 {
                        (2 + remove_surcharge, 2)
                    } else {
                        (2, (2 - reverse_trash_discount).max(0))
                    }),
                    _ => None,
                })
            })
            .unwrap_or((2, 2))
    }

    pub fn remove_tag_price(&self) -> i16 {
        self.tag_costs().0
    }

    pub fn trash_resource_price(&self) -> i16 {
        self.tag_costs().1
            + runner::bonuses(self)
                .filter_map(|m| match m {
                    cards::Modifier::ResourceTrashCredits(n) => Some(n),
                    _ => None,
                })
                .sum::<i16>()
    }

    pub fn resource_trashable(&self, p: &Piece) -> bool {
        !definition(p.id).is_some_and(|d| d.modifiers.contains(&cards::Modifier::LastResourceOnly))
            || !self.rig.iter().any(|other| {
                other.uid != p.uid && other.faceup && other.id.card().kind == Kind::Resource
            })
    }

    /// The extra payment is a number of cards trashed from HQ. It is
    /// independent of credit discounts and of protection on the target.
    pub fn resource_trash_hq(&self, uid: Uid) -> usize {
        let Some(p) = self.piece(uid) else {
            return 0;
        };
        let tax: i16 = crate::runner::bonuses(self)
            .filter_map(|m| match m {
                cards::Modifier::ResourceTrashTax { subtype, amount }
                    if p.id.card().has_subtype(subtype) =>
                {
                    Some(amount)
                }
                _ => None,
            })
            .sum();
        let surcharge = definition(p.id)
            .into_iter()
            .flat_map(|d| d.modifiers)
            .filter_map(|m| match *m {
                cards::Modifier::SelfTrashTaxAtThreat { threat, amount }
                    if self.corp.points.max(self.runner.points) >= threat =>
                {
                    Some(amount)
                }
                _ => None,
            })
            .sum::<i16>();
        (tax + surcharge).max(0) as usize
    }

    /// Restrictions on the basic advance action don't block counter placement.
    pub fn can_advance_now(&self, p: &Piece) -> bool {
        self.advancement_blocked != Some(self.serial)
            && !definition(p.id).is_some_and(|d| {
                d.modifiers.iter().any(
                    |m| matches!(m, cards::Modifier::AdvanceAtPoints(n) if self.corp.points < *n),
                )
            })
    }

    pub fn advanceable(&self, p: &Piece) -> bool {
        p.id.card().kind == Kind::Agenda
            || definition(p.id).is_some_and(|d| d.advanceable(p.rezzed))
    }
    pub fn requirement(&self, p: &Piece) -> i16 {
        self.requirement_parts(p).0
    }
    /// Total and the contribution of the agenda's own printed text.
    pub fn requirement_parts(&self, p: &Piece) -> (i16, i16) {
        let base = p.id.card().advancement.unwrap_or_default();
        let Some(rule) = definition(p.id) else {
            return (base, 0);
        };
        let own = rule.requirement.map_or(0, |f| {
            let mut stats = self.stats();
            stats.bad_pub = self.effective_bad_pub();
            f(stats)
        });
        let mut adjustment = own;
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
            if let Some(text) = definition(program.id) {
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
        ((base + adjustment).max(0), own)
    }

    pub(crate) fn corp_paid(&self, out: &mut Vec<Action>) {
        // Installed-card choices follow server order before the paid abilities.
        // In particular a score can precede a rez in a later remote.
        let scoring = self.active == Corp && self.phase != Phase::End && !self.scoring_blocked();
        self.installed_options(out, None, scoring);
        corp_extra::paid_options(self, out);
    }
    pub(crate) fn rig_ice_rez_tax(&self, ice: &Piece) -> i16 {
        runner::active(self)
            .flat_map(|source| {
                definition(source.id)
                    .into_iter()
                    .flat_map(|d| d.modifiers)
                    .map(move |&m| (source.host, m))
            })
            .filter_map(|(host, m)| match m {
                cards::Modifier::HostServerRezTax(n)
                    if host.is_some_and(|id| {
                        self.servers.iter().any(|s| {
                            s.ice.iter().any(|p| p.uid == id)
                                && s.ice.iter().any(|p| p.uid == ice.uid)
                        })
                    }) =>
                {
                    Some(n)
                }
                cards::Modifier::FirstIceRezTax(n) if !self.runner_state.ice_rezzed => Some(n),
                cards::Modifier::IceRezTax(n) => Some(n),
                cards::Modifier::IceFeePerSub { at_least } if self.corp.credits >= at_least => {
                    Some(run::live_subroutines(self, ice).count() as i16)
                }
                cards::Modifier::IceSubtypeRezTax(class, n)
                    if class.subtype().is_none_or(|t| self.ice_has_type(ice, t)) =>
                {
                    Some(n)
                }
                _ => None,
            })
            .sum()
    }
    pub(crate) fn ice_rez_available(&self, reserved: usize) -> bool {
        self.run
            .as_ref()
            .and_then(|r| r.ice_rezzes_left)
            .is_none_or(|left| usize::from(left) > reserved)
    }

    pub fn ice_rez_cost(&self, card: &Piece) -> Option<i16> {
        if self.run.is_some()
            && self.runner_state.outer_ice_block == Some(self.serial)
            && self
                .servers
                .iter()
                .any(|s| s.ice.last().is_some_and(|p| p.uid == card.uid))
        {
            return None;
        }
        let adjustment = self
            .ice_text(card)?
            .rez_adjustment
            .map_or(0, |cost| cost(&run::IceContext { game: self, card }));
        let mut price = card.id.card().cost? + self.ice_rez_tax(card) + adjustment;
        if self.heist.is_some() {
            price -= crate::heist::systems::ice_discount(self);
        }
        for m in self.local_modifiers(card, true) {
            if let cards::Modifier::IceRezDiscountHere(n) = m {
                price -= n;
            }
        }
        if !self.runner_state.ice_rezzed && self.is_tagged() {
            for source in self.corp_sources() {
                for modifier in definition(source.id).into_iter().flat_map(|d| d.modifiers) {
                    if let cards::Modifier::FirstIceDiscountPerTag(rate) = modifier {
                        price -= i16::from(self.effective_tags()) * rate;
                    }
                }
            }
        }
        for m in self
            .corp_sources()
            .filter_map(|p| definition(p.id))
            .flat_map(|d| d.modifiers)
        {
            if let cards::Modifier::IceDiscountPerClick(subtype) = m
                && self.ice_has_type(card, subtype)
            {
                price -= i16::from(self.runner.clicks);
            }
        }
        Some((price - self.ice_discount_from_agendas()).max(0))
    }
    pub fn discounted_rez_cost(&self, p: &Piece, discount: i16) -> Option<i16> {
        if p.rezzed || self.rez_locked(p.uid) {
            return None;
        }
        let cost = match p.id.card().kind {
            Kind::Ice if self.ice_rez_available(0) => self.ice_rez_cost(p)?,
            Kind::Asset | Kind::Upgrade => self.root_rez_cost(p)?,
            _ => return None,
        };
        let price = (cost - discount).max(0);
        let min = self.rez_minimum(p.id, price).ok()?;
        (min <= self.corp.credits || min <= self.rez_funds(p.uid)).then_some(price)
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
    pub(crate) fn derez(&mut self, uid: Uid) -> Result<()> {
        self.derez_by(Corp, uid)
    }

    pub(crate) fn derez_by(&mut self, actor: Side, uid: Uid) -> Result<()> {
        self.mark_derezzed(actor, uid)?;
        runner::derezzed(self, uid, actor == Side::Runner)
    }

    pub(crate) fn mark_derezzed(&mut self, actor: Side, uid: Uid) -> Result<()> {
        let p = self
            .piece_mut(uid)
            .filter(|p| p.rezzed && !p.fixed_installation())
            .ok_or("Missing derez target")?;
        p.rezzed = false;
        p.faceup = false;
        p.runner_seen = true;
        let card = Source::from(&*p);
        let receipt = self.record_occurrence(Occurrence::Derezzed { card, by: actor });
        self.resolved_by(receipt);
        if card.print.card().kind == Kind::Ice
            && let Some(run) = &mut self.run
        {
            run.derezzed_ice = true;
        }
        self.prefix_order.retain(|&p| p != uid);
        self.rez_marks.retain(|&(source, _)| source != uid);
        self.ice_types.retain(|&(source, _)| source != uid);
        Ok(())
    }

    pub fn rez(&mut self, uid: Uid, cost: i16) -> Result<()> {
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
        crate::pay::corp::Bill::Rez(uid, None).pay(self, cost)
    }

    pub(crate) fn complete_rez(&mut self, uid: Uid, paid: i16) -> Result<()> {
        let first = !self.runner_state.ice_rezzed;
        let (kind, receipt) = self.activate(uid, paid)?;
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
        if self.active == Corp {
            if ice {
                runner::ice_rezzed(self, uid, first)?;
            } else {
                runner::notify_on(self, Event::RootRezzed, Some(uid))?;
            }
        }
        self.during_event(receipt, |g| g.rez_triggers(uid))?;
        if ice && first {
            self.trigger_on(self.corp.identity.uid, Event::FirstIceRezzed, Some(uid))?;
        }
        if self.active == Runner {
            if ice {
                runner::ice_rezzed(self, uid, first)?;
            } else {
                runner::notify_on(self, Event::RootRezzed, Some(uid))?;
            }
        }
        Ok(())
    }

    /// Make the copy active and enforce uniqueness before reactions.
    pub(crate) fn activate(
        &mut self,
        uid: Uid,
        paid: i16,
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
        self.resolved_by(receipt);
        self.record_grant(receipt, print.card().cost.unwrap_or_default(), paid);
        if definition(print).is_some_and(|d| {
            d.modifiers
                .iter()
                .any(|m| matches!(m, cards::Modifier::RunnerPointTax(_)))
        }) {
            self.refresh_runner_points()?;
        }
        self.register_prefix(uid, print);
        self.during_event(receipt, |g| crate::pay::corp::refill_rezzed(g, uid));
        if print.card().kind == Kind::Ice {
            self.runner_state.ice_rezzed = true;
            if let Some(r) = &mut self.run
                && !r.rezzed_ice.contains(&uid)
            {
                r.rezzed_ice.push(uid);
            }
            if let Some(remaining) = self.run.as_mut().and_then(|r| r.ice_rezzes_left.as_mut()) {
                *remaining = remaining.checked_sub(1).ok_or("Cannot rez")?;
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

    /// Capture the opportunity before any nested effect can create a
    /// second matching occurrence. A blanked identity does not see it.
    pub(crate) fn first_identity_trigger(
        &mut self,
        event: Event,
        subject: Option<Uid>,
    ) -> Result<()> {
        if self.corp.identity.used == Some(self.serial)
            || !self.matches_trigger(&self.corp.identity, event)
        {
            return Ok(());
        }
        self.corp.identity.used = Some(self.serial);
        self.trigger_on(self.corp.identity.uid, event, subject)
    }

    pub(crate) fn rez_triggers(&mut self, uid: Uid) -> Result<()> {
        if self
            .run
            .as_ref()
            .is_some_and(|r| r.phase != run::Window::RunEnd)
            && let Some(p) = self.piece(uid)
            && p.id.card().kind == Kind::Ice
            && !self.suppressed(self.corp.identity.uid)
            && let Some(strength) = definition(self.corp.identity.id).and_then(|d| {
                d.modifiers.iter().find_map(|m| match *m {
                    cards::Modifier::GrantOnRez { subtypes, strength }
                        if subtypes.iter().any(|s| self.ice_has_type(p, s)) =>
                    {
                        Some(strength)
                    }
                    _ => None,
                })
            })
        {
            let by = self.corp.identity.id;
            run::grant(self, uid, by)?;
            self.run
                .as_mut()
                .ok_or("Missing run")?
                .strengthen(uid, strength);
        }
        if self
            .piece(uid)
            .is_some_and(|p| self.corp_has_type(p, "advertisement"))
        {
            self.first_identity_trigger(Event::FirstAdvertisementRez, Some(uid))?;
        }
        if self.run.as_ref().is_some_and(|r| {
            self.server(&r.server)
                .is_some_and(|s| s.ice.iter().chain(&s.root).any(|p| p.uid == uid))
        }) {
            self.trigger(uid, Event::RezzedAgainstThisServer)?;
        }
        let observers: Vec<_> = self
            .servers
            .iter()
            .flat_map(|s| s.root.iter().chain(&s.ice))
            .filter(|p| p.rezzed && self.matches_trigger(p, Event::CardRezzed))
            .map(|p| p.uid)
            .collect();
        for source in observers.into_iter().rev() {
            self.trigger_on(source, Event::CardRezzed, Some(uid))?;
        }
        if let Some(id) = self.piece(uid).map(|p| p.id) {
            if id.card().kind == Kind::Ice {
                self.trigger_rezzed_roots(Event::IceRezzed)?;
            }
            self.foreign_corp_card(id)?;
        }
        if let Some(site) = self
            .servers
            .iter()
            .find(|site| site.root.iter().chain(&site.ice).any(|p| p.uid == uid))
        {
            let local: Vec<_> = site
                .root
                .iter()
                .filter(|p| {
                    p.uid != uid && p.rezzed && self.matches_trigger(p, Event::OtherRezzedHere)
                })
                .map(|p| p.uid)
                .collect();
            for source in local.into_iter().rev() {
                self.trigger_on(source, Event::OtherRezzedHere, Some(uid))?;
            }
        }
        self.trigger_ice_roots(uid, Event::IceRezzedHere)?;
        self.trigger(uid, Event::Rezzed)
    }
    pub(crate) fn foreign_corp_card(&mut self, id: PrintId) -> Result<()> {
        let faction = id.card().faction.as_str();
        if faction.starts_with("neutral") || faction != self.corp.identity.id.card().faction {
            self.trigger_rezzed_roots(Event::ForeignCorpCard)?;
        }
        Ok(())
    }

    pub fn steal(&mut self, uid: Uid) -> Result<()> {
        if !self.stolen_this_turn && !self.trashed_corp_this_turn {
            self.trigger(self.corp.identity.uid, Event::FirstInterference)?;
            runner::notify(self, Event::FirstInterference)?;
        }
        let first = !std::mem::replace(&mut self.stolen_this_turn, true);
        self.award(uid, Runner)?;
        if self.winner.is_none() {
            if first && !self.scored_this_turn {
                self.trigger_rezzed_roots(Event::FirstAgenda)?;
            }
            crate::heist::systems::collected(self, first)?;
        }
        Ok(())
    }
    // Card effects may waive the advancement requirement, never a score lock.
    pub(crate) fn may_score_installed(&self, p: &Piece) -> bool {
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
        let message = definition(p.id)?.scoring?.cost_restriction?;
        (!corp_extra::selection::has_target(self, p)).then_some(message)
    }

    pub(crate) fn award(&mut self, uid: Uid, seat: Side) -> Result<()> {
        if seat == Corp && self.piece(uid).is_some_and(|p| p.installed == self.serial) {
            self.apply_score_penalties()?;
        }
        if self.mission.is_some() {
            self.defer_mission();
            if seat == Corp {
                self.mission_score(uid);
            } else {
                self.mission_collect(uid);
            }
        }
        // Removing a root card does not destroy the empty server until settle.
        let origin = self
            .servers
            .iter()
            .position(|site| site.root.iter().any(|p| p.uid == uid));
        let suppressed = self.suppressed(uid);
        let solved = self.collected_for_puzzle(seat, uid);
        let from_archives = self.corp.discard.iter().any(|p| p.uid == uid);
        let waited = seat == Corp
            && self
                .piece(uid)
                .is_some_and(|p| p.installed != self.serial && p.advanced != self.serial);
        let excess = self
            .piece(uid)
            .filter(|p| seat == Corp && p.advancement > 0)
            .map_or(0, |p| (p.advancement - self.requirement(p)).max(0));
        let from = self.location_before_move(uid);
        if origin.is_some() {
            self.trash_hosted(uid)?;
        }
        let mut agenda = self.take(uid)?;
        if seat == Corp && origin.is_some() && !agenda.rezzed && !agenda.faceup {
            self.disclose();
        }
        let points = agenda.id.card().points.ok_or("Expected agenda")?;
        if seat == Corp {
            self.scored_older_agenda |= agenda.installed < self.serial;
            agenda.scored_advancement = agenda.advancement;
            agenda.scored_excess = excess;
        }
        agenda.faceup = true;
        let movement = self.award_agenda(agenda, seat, from)?;
        if seat == Runner && !from_archives {
            self.stolen_outside_archives = true;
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
            self.scored_points += points;
            let first = !self.scored_this_turn && !self.stolen_this_turn;
            self.scored_this_turn = true;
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
                runner::notify_on(g, Event::Scored, Some(uid))?;
                corp_extra::score_reactions(g, uid, origin, first, waited)
            });
        }
        // Punishment for a steal uses the printed value, independently
        // of point modifiers while the card is in a score area.
        self.stolen_points += points;
        if let Some(index) = origin {
            let event = Event::StolenFromServer;
            let sources = self.servers[index]
                .root
                .iter()
                .chain(&self.servers[index].ice)
                .filter(|p| p.rezzed && self.matches_trigger(p, event))
                .map(|p| p.uid)
                .collect();
            self.order_triggers(event, sources, Vec::new())?;
        }
        let observers: Vec<_> = self
            .corp
            .scored
            .iter()
            .chain(
                self.servers
                    .iter()
                    .flat_map(|s| &s.root)
                    .filter(|p| p.rezzed),
            )
            .filter(|p| self.matches_trigger(p, Event::AgendaStolen))
            .map(|p| p.uid)
            .collect();
        for source in observers.into_iter().rev() {
            self.trigger_on(source, Event::AgendaStolen, Some(uid))?;
        }
        runner::notify_on(self, Event::Stolen, Some(uid))?;
        self.trigger(self.corp.identity.uid, Event::Stolen)?;
        if !suppressed {
            self.trigger(uid, Event::Stolen)?;
        }
        Ok(())
    }
    pub(crate) fn complete_advance(&mut self, uid: Uid) -> Result<()> {
        let turn = self.serial;
        self.piece_mut(uid)
            .ok_or("Missing advancement target")?
            .advanced = turn;
        self.place_advancement(uid, 1)?;
        if self.piece(uid).is_some_and(|p| p.advancement == 1) {
            self.trigger(self.corp.identity.uid, Event::AdvancedFromZero)?;
        }
        self.trigger_current(Runner, Event::Advanced)?;
        self.trigger_conditions(uid, Event::Advanced)?;
        self.trigger(uid, Event::Advanced)?;
        if let Some(site) = self
            .servers
            .iter()
            .find(|s| s.root.iter().chain(&s.ice).any(|p| p.uid == uid))
        {
            let sources: Vec<_> = site
                .root
                .iter()
                .filter(|p| p.rezzed && p.used != Some(turn) && !self.suppressed(p.uid))
                .filter(|p| self.matches_trigger(p, Event::FirstAdvanceHere))
                .map(|p| p.uid)
                .collect();
            for source in sources.into_iter().rev() {
                self.piece_mut(source)
                    .ok_or("Missing advancement source")?
                    .used = Some(turn);
                self.trigger_on(source, Event::FirstAdvanceHere, Some(uid))?;
            }
        }
        self.after_action()
    }

    pub(crate) fn corp_apply(&mut self, a: Action) -> Result<()> {
        match a {
            Action::Rez { uid, cost } => return self.begin_rez(uid, cost),
            Action::Score(uid) => {
                let p = self.piece(uid).ok_or("Missing agenda")?;
                if definition(p.id)
                    .and_then(|d| d.scoring?.cost_restriction)
                    .is_some()
                {
                    self.queue.push(crate::effects::Task::CompleteScore(uid));
                    return corp_extra::selection::apply(
                        self,
                        uid,
                        None,
                        cards::Selection::Installed { margin: 0 },
                    );
                }
                return self.award(uid, Corp);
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
                let id = self.piece(uid).ok_or("Missing operation")?.id;
                self.spend(Corp, self.play_clicks(id))?;
                if definition(id).is_some_and(|d| d.variable_play_cost()) {
                    self.pay(Corp, cost)?;
                    self.after_action()?;
                    return corp_extra::orders::choose_amount(self, uid);
                }
                let replay = self.corp.discard.iter().any(|p| p.uid == uid);
                let card = self.take(uid)?;
                self.pay(Corp, cost)?;
                if replay {
                    let terms = definition(id)
                        .and_then(|d| d.archive_play)
                        .ok_or("Cannot play this operation from Archives")?;
                    self.resolve_play(card, Some(terms))?;
                } else {
                    self.play_card(card)?;
                }
            }
            Action::Ability { uid, index } if corp_extra::is_paid(self, uid, index) => {
                return corp_extra::paid(self, uid, index);
            }
            Action::Ability { uid, index } => {
                let p = self.piece(uid).ok_or("Missing ability")?;
                let a = definition(p.id)
                    .and_then(|d| d.ability(index))
                    .ok_or("Unknown ability")?;
                let cash_out = a.cash_out_effect(self.ability_counters(p));
                match a.cost {
                    Cost::ClickAdvance(n) => {
                        self.spend(Corp, 1)?;
                        self.spend_advancement(uid, n)?;
                        self.piece_mut(uid).ok_or("Missing ability source")?.used =
                            Some(self.serial);
                    }
                    Cost::ClickRemoveTag => {
                        self.spend(Corp, 1)?;
                        // The consequence waits for the cost and its responses.
                        self.effects(Corp, uid, a.effects())?;
                        self.remove_tags_by(Corp, 1)?;
                        return self.after_action();
                    }
                    Cost::ClickAgenda(n) => {
                        self.spend(Corp, 1)?;
                        self.spend_agenda(uid, n)?;
                        if a.once {
                            self.piece_mut(uid).ok_or("Missing source")?.used = Some(self.serial);
                        }
                    }
                    Cost::ClickAndTrash(n) => {
                        self.spend(Corp, n)?;
                        self.trash(uid)?;
                    }
                    Cost::ClickPower(n) | Cost::ClickPowerAndTrash(n) => {
                        self.spend(Corp, 1)?;
                        self.spend_power(uid, n)?;
                        if matches!(a.cost, Cost::ClickPowerAndTrash(_)) {
                            self.trash_as_cost(uid)?;
                        }
                    }
                    Cost::ClickThenPay(_) => self.spend(Corp, 1)?,
                    Cost::ClickAndPay(n) => {
                        self.spend(Corp, 1)?;
                        self.pay(Corp, n)?;
                    }
                    Cost::Click(count) if a.swaps_ice() => {
                        let order = trace7_cards::Orders::SwapIce(Some(count));
                        self.effects(
                            Corp,
                            uid,
                            &[trace7_cards::Effect::Corp(
                                trace7_cards::CorpEffect::Orders(order),
                            )],
                        )?;
                    }
                    Cost::Click(count) => {
                        self.spend(Corp, count)?;
                        self.piece_mut(uid).ok_or("Missing source")?.used = Some(self.serial);
                    }
                    Cost::Expend { clicks, credits } => {
                        let id = p.id;
                        self.spend(Corp, clicks)?;
                        self.pay(Corp, credits)?;
                        self.trigger_on(
                            self.corp.identity.uid,
                            Event::OperationOrExpend,
                            Some(uid),
                        )?;
                        self.reveal_by_corp(id);
                        self.trash_by(Corp, uid)?;
                    }
                    _ => return Err("Invalid Corp cost"),
                }
                if let Some(effect) = cash_out {
                    self.effects(Corp, uid, &[effect])?;
                } else {
                    self.effects(Corp, uid, a.effects())?;
                }
            }
            Action::Purge => self.purge_for(3)?,
            Action::Trash(uid) => {
                let count = self.resource_trash_hq(uid);
                if self.corp.hand.len() < count {
                    return Err("Not enough cards in HQ");
                }
                self.spend(Corp, 1)?;
                self.pay(Corp, self.trash_resource_price())?;
                // Settle each payment separately. A saved hand choice keeps
                // the remaining costs and target on the normal effect stack.
                for i in 0..=count {
                    self.queue.push(crate::effects::Task::Apply {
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
            }
            _ => return Err("Unexpected Corp choice"),
        }
        self.after_action()
    }
}
