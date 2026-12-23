//! Card-independent Corp click actions, paid abilities and installations.
use super::*;
use Side::{Corp, Runner};
use cards::Cost;

pub(crate) mod history;
pub(crate) mod install;
mod rez;
mod scoring;
mod upgrades;
pub use install::Replacement;

impl Game {
    fn click_abilities(&self, p: &Piece, out: &mut Vec<Action>) {
        let Some(def) = definition(p.id) else { return };
        for (index, ability) in def.abilities.iter().enumerate() {
            let allowed = match ability.cost {
                Cost::Click(n) | Cost::ClickAndTrash(n) => n <= self.corp.clicks,
                Cost::ClickAdvance(n) => self.corp.clicks > 0 && p.advancement >= i16::from(n),
                Cost::ClickAgenda(n) => self.corp.clicks > 0 && p.agenda >= i16::from(n),
                Cost::ClickRemoveTag => self.corp.clicks > 0 && self.runner.tags > 0,
                Cost::ClickPower(n) => self.corp.clicks > 0 && p.power >= i16::from(n),
                Cost::ClickThenPay(n) | Cost::ClickAndPay(n) => {
                    self.corp.clicks > 0 && self.corp.credits >= n
                }
                _ => false,
            };
            if allowed && self.meets_requirements(p, ability) {
                out.push(Action::Ability { uid: p.uid, index });
            }
        }
    }

    pub(crate) fn corp_options(&self, out: &mut Vec<Action>) {
        let credits = self.corp.credits;
        for p in &self.corp.hand {
            let printed = p.id.card();
            if let Some(def) = definition(p.id) {
                for (index, a) in def.abilities.iter().enumerate() {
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
                let cost = printed.cost.unwrap_or(0);
                if cost <= credits && self.can_play(p.id) {
                    out.push(Action::Play { uid, cost });
                }
                continue;
            }
            self.install_options(p, out);
        }
        for p in &self.corp.discard {
            let cost = p.id.card().cost.unwrap_or(0);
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
        if credits >= 1 && !self.advance_blocked {
            out.extend(
                installed()
                    .filter(|p| self.advanceable(p))
                    .map(|p| Action::Advance(p.uid)),
            );
        }
        if self.runner.tags > 0 && credits >= 2 {
            out.extend(
                self.rig
                    .iter()
                    .filter(|p| p.id.card().kind == Kind::Resource)
                    .map(|p| Action::Trash(p.uid)),
            );
        }
        if self.corp.clicks >= 3 {
            out.push(Action::Purge);
        }
        self.click_abilities(&self.corp.identity, out);
        for p in installed()
            .filter(|p| p.rezzed)
            .chain(self.scored_sources())
        {
            self.click_abilities(p, out);
        }
    }
    pub(crate) fn advanceable(&self, p: &Piece) -> bool {
        p.id.card().kind == Kind::Agenda
            || definition(p.id).is_some_and(|d| d.advanceable(p.rezzed))
    }
    pub fn requirement(&self, p: &Piece) -> i16 {
        let base = p.id.card().advancement.unwrap_or_default();
        let Some(rule) = definition(p.id) else {
            return base;
        };
        let mut adjustment = rule.requirement.map_or(0, |f| f(self.stats()));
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
        (base + adjustment).max(0)
    }

    pub(crate) fn corp_paid(&self, out: &mut Vec<Action>) {
        self.rez_options(out, None);
        corp_extra::paid_options(self, out);
        if self.active == Corp && self.phase != Phase::End && !self.scoring_blocked {
            out.extend(
                self.servers
                    .iter()
                    .flat_map(|s| &s.root)
                    .filter(|p| {
                        p.id.card().kind == Kind::Agenda
                            && p.cannot_score != Some(self.serial)
                            && p.advancement >= self.requirement(p)
                            && self.score_restriction(p).is_none()
                            && !(p.installed == self.serial
                                && definition(p.id).is_some_and(|d| {
                                    d.modifiers
                                        .contains(&cards::Modifier::CannotScoreOnInstallTurn)
                                }))
                    })
                    .map(|p| Action::Score(p.uid)),
            );
        }
    }
    pub(crate) fn rig_ice_rez_tax(&self, ice: &Piece) -> i16 {
        runner::bonuses(self)
            .filter_map(|m| match m {
                cards::Modifier::FirstIceRezTax(n) if !self.runner_state.ice_rezzed => Some(n),
                cards::Modifier::IceRezTax(n) => Some(n),
                cards::Modifier::IceSubtypeRezTax(class, n)
                    if class.subtype().is_none_or(|t| ice.id.card().has_subtype(t)) =>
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
        let adjustment = definition(card.id)?
            .ice?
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
        Some((price - self.ice_discount_from_agendas()).max(0))
    }
    pub(crate) fn rez_options(&self, out: &mut Vec<Action>, approached: Option<Uid>) {
        for p in self
            .servers
            .iter()
            .flat_map(|s| s.root.iter().chain(&s.ice))
        {
            let c = p.id.card();
            if p.rezzed
                || c.kind == Kind::Agenda
                || (c.kind == Kind::Ice && approached != Some(p.uid))
            {
                continue;
            }
            let cost = if c.kind == Kind::Ice {
                self.ice_rez_cost(p)
            } else {
                self.root_rez_cost(p)
            };
            if let Some(cost) = cost
                && self
                    .rez_minimum(p.id, cost)
                    .is_ok_and(|min| min <= self.corp.credits)
            {
                out.push(Action::Rez { uid: p.uid, cost });
            }
        }
    }
    pub(crate) fn derez(&mut self, uid: Uid) -> Result<()> {
        let p = self
            .piece_mut(uid)
            .filter(|p| p.rezzed)
            .ok_or("Missing derez target")?;
        p.rezzed = false;
        p.faceup = false;
        p.runner_seen = true;
        runner::notify_host(self, Event::HostDerezzed, uid)
    }

    pub fn rez(&mut self, uid: Uid, cost: i16) -> Result<()> {
        if !self.ice_rez_available(0)
            && self
                .piece(uid)
                .is_some_and(|p| p.id.card().kind == Kind::Ice)
        {
            return Err("Cannot rez");
        }
        self.pay(Corp, cost)?;
        let first = !self.runner_state.ice_rezzed;
        let ice = self.activate(uid)? == Kind::Ice;
        if ice {
            crate::heist::systems::ice_rezzed(self)?;
        }
        if ice && self.active == Corp {
            runner::ice_rezzed(self, uid, first)?;
        }
        self.rez_triggers(uid)?;
        if ice && self.active == Runner {
            runner::ice_rezzed(self, uid, first)?;
        }
        Ok(())
    }

    /// Make the copy active and enforce uniqueness before reactions.
    pub(crate) fn activate(&mut self, uid: Uid) -> Result<Kind> {
        let p = self.piece_mut(uid).ok_or("Unknown card")?;
        if p.rezzed {
            return Err("Already rezzed");
        }
        p.rezzed = true;
        let print = p.id;
        if print.card().kind == Kind::Ice {
            self.runner_state.ice_rezzed = true;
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
        Ok(print.card().kind)
    }

    pub(crate) fn rez_triggers(&mut self, uid: Uid) -> Result<()> {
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
        self.trigger_ice_roots(uid, Event::IceRezzedHere)?;
        self.trigger(uid, Event::Rezzed)
    }
    pub fn steal(&mut self, uid: Uid) -> Result<()> {
        if !self.stolen_this_turn && !self.trashed_corp_this_turn {
            self.trigger(self.corp.identity.uid, Event::FirstInterference)?;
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
    pub fn score_restriction(&self, p: &Piece) -> Option<&'static str> {
        let message = definition(p.id)?.scoring?.cost_restriction?;
        (!corp_extra::selection::has_target(self, p)).then_some(message)
    }

    pub(crate) fn award(&mut self, uid: Uid, seat: Side) -> Result<()> {
        if self.mission.is_some() {
            self.defer_mission();
            if seat == Corp {
                self.mission_score(uid);
            } else {
                self.mission_collect(uid);
            }
        }
        // Removing a root card does not destroy the empty server until settle.
        let origin = if seat == Corp {
            self.servers
                .iter()
                .position(|site| site.root.iter().any(|p| p.uid == uid))
        } else {
            None
        };
        let suppressed = self.suppressed(uid);
        let solved = self.collected_for_puzzle(seat, uid);
        let from_archives = self.corp.discard.iter().any(|p| p.uid == uid);
        let mut agenda = self.take(uid)?;
        let points = agenda.id.card().points.ok_or("Expected agenda")?;
        if seat == Corp {
            agenda.scored_advancement = agenda.advancement;
            corp_extra::dividends::load(&mut agenda);
        }
        agenda.faceup = true;
        agenda.clear_advancement();
        self.enter_score_area(agenda, seat, from_archives)?;
        self.record_occurrence(crate::Occurrence::Agenda(seat));
        if let Some(raid) = &mut self.heist {
            raid.agenda(uid, seat);
        }
        if solved {
            self.win(seat, "puzzleSolved");
            return Ok(());
        }
        if self.player(seat).points >= self.goal_for(seat) {
            self.win(seat, "points");
            return Ok(());
        }
        if seat == Corp {
            self.scored_points += points;
            let first = !self.scored_this_turn && !self.stolen_this_turn;
            self.scored_this_turn = true;
            runner::notify_on(self, Event::Scored, Some(uid))?;
            return corp_extra::score_reactions(self, uid, origin, first);
        }
        // Punishment for a steal uses the printed value, independently
        // of point modifiers while the card is in a score area.
        self.stolen_points += points;
        runner::notify_on(self, Event::Stolen, Some(uid))?;
        self.trigger(self.corp.identity.uid, Event::Stolen)?;
        if !suppressed {
            self.trigger(uid, Event::Stolen)?;
        }
        Ok(())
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
                self.pay(Corp, 1)?;
                let p = self.piece_mut(uid).ok_or("Missing advancement target")?;
                p.advancement += 1;
                if p.advancement == 1 {
                    self.trigger(self.corp.identity.uid, Event::AdvancedFromZero)?;
                }
                self.trigger(uid, Event::Advanced)?;
            }
            Action::Play { uid, cost } => {
                let id = self.piece(uid).ok_or("Missing operation")?.id;
                self.spend(Corp, self.play_clicks(id))?;
                if definition(id).is_some_and(|d| d.variable_play_cost()) {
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
                    .and_then(|d| d.abilities.get(index))
                    .ok_or("Unknown ability")?;
                let cash_out = a.cash_out_effect(self.ability_counters(p));
                match a.cost {
                    Cost::ClickAdvance(n) => {
                        self.spend(Corp, 1)?;
                        let serial = self.serial;
                        let p = self.piece_mut(uid).ok_or("Missing ability source")?;
                        p.spend_advancement(n)?;
                        p.used = Some(serial);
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
                    Cost::ClickPower(n) => {
                        self.spend(Corp, 1)?;
                        self.piece_mut(uid)
                            .ok_or("Missing source")?
                            .spend_power(n)?;
                    }
                    Cost::ClickThenPay(_) => self.spend(Corp, 1)?,
                    Cost::ClickAndPay(n) => {
                        self.spend(Corp, 1)?;
                        self.pay(Corp, n)?;
                    }
                    Cost::Click(count) => {
                        self.spend(Corp, count)?;
                        self.piece_mut(uid).ok_or("Missing source")?.used = Some(self.serial);
                    }
                    Cost::Expend { clicks, credits } => {
                        let id = p.id;
                        self.spend(Corp, clicks)?;
                        self.pay(Corp, credits)?;
                        self.revealed.push(id);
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
            Action::Purge => {
                self.spend(Corp, 3)?;
                self.purge()?;
            }
            Action::Trash(uid) => {
                self.spend(Corp, 1)?;
                self.pay(Corp, 2)?;
                self.trash_by(Corp, uid)?;
            }
            _ => return Err("Unexpected Corp choice"),
        }
        self.after_action()
    }
}
