//! Card-independent Corp click actions, paid abilities and installations.
use super::*;
use Side::{Corp, Runner};
use cards::Cost;

pub(crate) mod history;
pub(crate) mod install;
mod scoring;
pub use install::Replacement;

impl Game {
    fn click_abilities(&self, p: &Piece, out: &mut Vec<Action>) {
        let Some(def) = definition(p.id) else { return };
        for (index, ability) in def.abilities.iter().enumerate() {
            let allowed = match ability.cost {
                Cost::Click(n) => n <= self.corp.clicks,
                Cost::ClickPower(n) => self.corp.clicks > 0 && p.power >= i16::from(n),
                Cost::ClickThenPay(n) => self.corp.clicks > 0 && self.corp.credits >= n,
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
        let installed = || {
            self.servers
                .iter()
                .flat_map(|s| s.root.iter().chain(&s.ice))
        };
        if credits >= 1 {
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
        for p in installed().filter(|p| p.rezzed) {
            self.click_abilities(p, out);
        }
    }
    pub(crate) fn advanceable(&self, p: &Piece) -> bool {
        p.id.card().kind == Kind::Agenda || definition(p.id).is_some_and(|d| d.advanceable)
    }
    pub fn requirement(&self, p: &Piece) -> i16 {
        let base = p.id.card().advancement.unwrap_or_default();
        let adjustment = definition(p.id).and_then(|rule| rule.requirement);
        (base + adjustment.map_or(0, |f| f(self.stats()))).max(0)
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
    pub(crate) fn rig_ice_rez_tax(&self) -> i16 {
        self.rig
            .iter()
            .filter(|p| p.faceup)
            .filter_map(|p| definition(p.id))
            .flat_map(|d| d.modifiers)
            .filter_map(|m| match m {
                cards::Modifier::IceRezTax(n) => Some(*n),
                _ => None,
            })
            .sum()
    }
    pub(crate) fn rez_options(&self, out: &mut Vec<Action>, approached: Option<Uid>) {
        let tax = if approached.is_some() {
            self.ice_rez_tax()
        } else {
            0
        };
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
            if let Some(cost) = c
                .cost
                .map(|n| if c.kind == Kind::Ice { n + tax } else { n })
                && cost <= self.corp.credits
            {
                out.push(Action::Rez { uid: p.uid, cost });
            }
        }
    }
    pub fn rez(&mut self, uid: Uid, cost: i16) -> Result<()> {
        self.pay(Corp, cost)?;
        let p = self.piece_mut(uid).ok_or("Unknown card")?;
        if p.rezzed {
            return Err("Already rezzed");
        }
        p.rezzed = true;
        let print = p.id;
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
        if print.card().kind == Kind::Ice && self.active == Corp {
            runner::agenda(self, Event::IceRezzed)?;
        }
        if self.run.as_ref().is_some_and(|r| {
            self.server(&r.server)
                .is_some_and(|s| s.ice.iter().chain(&s.root).any(|p| p.uid == uid))
        }) {
            self.trigger(uid, Event::RezzedAgainstThisServer)?;
        }
        self.trigger_rezzed_roots(Event::CardRezzed)?;
        self.trigger(uid, Event::Rezzed)?;
        if print.card().kind == Kind::Ice && self.active == Runner {
            runner::agenda(self, Event::IceRezzed)?;
        }
        Ok(())
    }
    pub fn steal(&mut self, uid: Uid) -> Result<()> {
        if !self.stolen_this_turn && !self.trashed_corp_this_turn {
            self.trigger(self.corp.identity.uid, Event::FirstInterference)?;
        }
        self.stolen_this_turn = true;
        self.award(uid, Runner)
    }
    fn award(&mut self, uid: Uid, seat: Side) -> Result<()> {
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
            corp_extra::dividends::load(&mut agenda);
        }
        agenda.faceup = true;
        agenda.clear_advancement();
        self.enter_score_area(agenda, seat, from_archives)?;
        if solved {
            self.win(seat, "puzzleSolved");
            return Ok(());
        }
        if self.player(seat).points >= self.goal {
            self.win(seat, "points");
            return Ok(());
        }
        if seat == Corp {
            self.scored_points += points;
            runner::agenda(self, Event::Scored)?;
            return corp_extra::score_reactions(self, uid, origin);
        }
        runner::agenda(self, Event::Stolen)?;
        self.trigger(self.corp.identity.uid, Event::Stolen)?;
        if !suppressed {
            self.trigger(uid, Event::Stolen)?;
        }
        Ok(())
    }
    pub(crate) fn corp_apply(&mut self, a: Action) -> Result<()> {
        match a {
            Action::Rez { uid, cost } => return self.rez(uid, cost),
            Action::Score(uid) => return self.award(uid, Corp),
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
            }
            Action::Play { uid, cost } => {
                let id = self.piece(uid).ok_or("Missing operation")?.id;
                self.spend(Corp, Self::play_clicks(id))?;
                if definition(id).is_some_and(|d| d.variable_play_cost()) {
                    self.after_action()?;
                    return corp_extra::orders::choose_amount(self, uid);
                }
                let card = self.take(uid)?;
                self.pay(Corp, cost)?;
                self.play_card(card)?;
            }
            Action::Ability { uid, index } if corp_extra::is_paid(self, uid, index) => {
                return corp_extra::paid(self, uid, index);
            }
            Action::Ability { uid, index } => {
                let p = self.piece(uid).ok_or("Missing ability")?;
                let a = definition(p.id)
                    .and_then(|d| d.abilities.get(index))
                    .ok_or("Unknown ability")?;
                match a.cost {
                    Cost::ClickPower(n) => {
                        self.spend(Corp, 1)?;
                        self.piece_mut(uid).ok_or("Missing source")?.power -= i16::from(n);
                    }
                    Cost::ClickThenPay(_) => self.spend(Corp, 1)?,
                    Cost::Click(count) => {
                        self.spend(Corp, count)?;
                        self.piece_mut(uid).ok_or("Missing source")?.used = Some(self.serial);
                    }
                    Cost::Expend { clicks, credits } => {
                        let id = p.id;
                        self.spend(Corp, clicks)?;
                        self.pay(Corp, credits)?;
                        self.revealed.push(id);
                        self.trash(uid)?;
                    }
                    _ => return Err("Invalid Corp cost"),
                }
                self.effects(Corp, uid, a.effects())?;
            }
            Action::Purge => {
                self.spend(Corp, 3)?;
                self.purge();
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
