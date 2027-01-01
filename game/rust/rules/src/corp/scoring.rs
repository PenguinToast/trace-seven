//! Adjust the public score as soon as a card joins the score area or
//! its agenda counters change, before later reactions can resolve.
use crate::{
    CounterKind, EventRef, Game, Location, Occurrence, Piece, Result, ScoreExit, Side, Source,
    definition,
};
use trace7_cards::behavior::{Damage, ScoreEntry, Scoring};
use trace7_cards::{Event, Modifier};

#[cfg(test)]
mod tests;

// Adding an accessed card directly to the score area preserves its
// provenance without firing the agenda score or steal instructions.
enum Acquisition {
    Agenda(Location),
    Direct(Option<Location>),
}

// Entry abilities see the original zone, including any suppression there.
// The server being breached need not be the source of the agenda.
fn agenda_entry(side: Side, from: &Location, suppressed: bool) -> Option<ScoreEntry> {
    (!suppressed).then_some(ScoreEntry {
        side,
        from_archives: *from == Location::Discard,
    })
}

impl Piece {
    fn apply_entry_counters(&mut self, entry: Option<ScoreEntry>) -> Result<()> {
        if let Some(entry) = entry {
            let n = (Scoring::for_print(self.id).added_counters)(entry);
            self.agenda = self.agenda.checked_add(n).ok_or("Agenda counter limit")?;
        }
        Ok(())
    }

    pub(crate) fn excess_counters(&self) -> Option<i16> {
        definition(self.id)?
            .modifiers
            .iter()
            .find_map(|m| match *m {
                Modifier::AgendaPerExcess { rate, threshold } => {
                    let excess = threshold.map_or(self.scored_excess, |base| {
                        (self.scored_advancement - base).max(0)
                    });
                    rate.checked_mul(excess)
                }
                _ => None,
            })
    }

    pub(crate) fn forfeitable(&self) -> bool {
        Scoring::for_print(self.id).forfeitable
    }

    pub fn score_active(&self, side: Side) -> bool {
        (Scoring::for_print(self.id).active)(side, self.agenda)
    }

    fn intrinsic_points(&self, side: Side) -> Option<i16> {
        let base = self.score_value.or(self.id.card().points)?;
        Some(Scoring::for_print(self.id).value(side, self.agenda, base))
    }

    pub fn score_points(&self, side: Side) -> Option<i16> {
        self.intrinsic_points(side)?.checked_add(self.hosted_points)
    }
}

#[derive(Clone, Copy)]
enum AgendaCounters {
    Load(i16),
    Change(i16),
}

impl crate::Player {
    // An exchange moves the card with its points and forfeit restriction.
    // Other non-agendas added as points can still pay this cost.
    pub(crate) fn forfeitable_agendas(&self) -> impl Iterator<Item = &Piece> {
        self.scored.iter().filter(|p| p.forfeitable())
    }

    pub(crate) fn can_forfeit(&self) -> bool {
        self.forfeitable_agendas().next().is_some()
    }
}

impl Game {
    pub fn scoring_lock(&self, target: crate::Uid) -> Option<&crate::ScoreLock> {
        self.score_locks
            .iter()
            .find(|lock| lock.target.is_none())
            .or_else(|| {
                self.score_locks
                    .iter()
                    .find(|lock| lock.target == Some(target))
            })
    }

    pub fn scoring_blocked(&self) -> bool {
        self.score_locks.iter().any(|lock| lock.target.is_none())
    }

    pub(crate) fn cannot_score(&self, uid: crate::Uid) -> bool {
        self.score_locks.iter().any(|lock| lock.target == Some(uid))
    }

    pub(crate) fn block_scoring(&mut self, source: crate::Uid, target: Option<crate::Uid>) {
        self.score_locks.push(crate::ScoreLock {
            target,
            declaration: self.piece(source).map(Source::from),
            scope: crate::ScoreScope::Score,
        });
    }

    /// Generic scoring reminders must not distinguish agendas from other
    /// unrevealed root cards. Revealed non-agendas cannot normally score.
    pub(crate) fn prevent_score(&mut self, source: crate::Uid, target: crate::Uid) {
        let Some(card) = self.piece(target) else {
            return;
        };
        let print = card.id.card();
        let announce = print.side == Side::Corp
            && print.kind != crate::Kind::Ice
            && ((!card.rezzed && !card.faceup) || print.kind == crate::Kind::Agenda);
        self.score_locks.push(crate::ScoreLock {
            target: Some(target),
            declaration: self.piece(source).filter(|_| announce).map(Source::from),
            scope: crate::ScoreScope::Score,
        });
    }

    /// Assets and other cards added as points still count for scoring and
    /// forfeiture, but their installed abilities do not follow them here.
    pub(crate) fn scored_agendas(&self, side: Side) -> impl Iterator<Item = &Piece> {
        self.player(side)
            .scored
            .iter()
            .filter(|p| p.id.card().kind == crate::Kind::Agenda)
    }

    /// Corp agenda rules in play. A condition that specifically counts
    /// scored cards or points still reads the score area itself.
    pub(crate) fn corp_agenda_text(&self) -> impl Iterator<Item = &Piece> {
        self.scored_agendas(Side::Corp).chain(self.copied_agenda())
    }

    pub(crate) fn agenda_modifiers(&self) -> impl Iterator<Item = (&Piece, Modifier)> {
        self.corp_agenda_text().flat_map(|p| {
            definition(self.ability_print(p))
                .into_iter()
                .flat_map(|d| d.modifiers)
                .map(move |&m| (p, m))
        })
    }

    /// Apply the attachment to the scored copy, preserving its underlying
    /// counter-dependent value and any unrelated points in the player's total.
    /// An exchange moves the attachment with its host. Leaving both score
    /// areas instead removes the modified score before trashing the attachment.
    pub(crate) fn apply_host_points(&mut self, uid: crate::Uid, delta: i16) -> Result<()> {
        let Some(side) = self.score_owner(uid) else {
            return Ok(());
        };
        let owner = self.player_mut(side);
        let host = owner
            .scored
            .iter_mut()
            .find(|p| p.uid == uid)
            .ok_or("Missing score host")?;
        host.hosted_points = host.hosted_points.checked_add(delta).ok_or("Point limit")?;
        owner.points = owner.points.checked_add(delta).ok_or("Point limit")?;
        if self.has_winning_score(side) {
            self.win(side, "points");
        }
        Ok(())
    }

    fn runner_point_taxes(&self) -> impl Iterator<Item = (&Piece, i16)> {
        self.servers
            .iter()
            .flat_map(crate::Server::non_ice)
            .filter(|p| p.rezzed)
            .flat_map(move |p| {
                definition(p.id)
                    .into_iter()
                    .flat_map(|d| d.modifiers)
                    .filter_map(move |m| {
                        let Modifier::RunnerPointTax(per) = *m else {
                            return None;
                        };
                        Some((p, if self.suppressed(p.uid) { 0 } else { per }))
                    })
            })
    }

    /// Contributing copies are distinct from the cards whose displayed
    /// values they change. The controller of the score area owns the sum.
    pub fn point_sources(&self, side: Side) -> impl Iterator<Item = (&Piece, i16)> {
        let scored = &self.player(side).scored;
        let base = scored
            .iter()
            .filter_map(move |p| Some((p, p.intrinsic_points(side)?)));
        let attachments = self.hosted.iter().filter_map(move |p| {
            let amount = p.host_point_modifier()?;
            scored
                .iter()
                .any(|host| Some(host.uid) == p.host)
                .then_some((p, amount))
        });
        let tax = (side == Side::Runner && self.runner_point_tax.is_some())
            .then(|| self.runner_point_taxes())
            .into_iter()
            .flatten()
            .filter_map(move |(p, n)| {
                Some((p, n.checked_mul(-i16::try_from(scored.len()).ok()?)?))
            });
        base.chain(attachments).chain(tax)
    }

    /// Recompute only when an active source could have left play, or its
    /// server's text may have been suppressed. Preserve external puzzle
    /// points and the printed values of individual cards across a swap.
    pub(crate) fn refresh_runner_points(&mut self) -> Result<()> {
        let mut tax = None;
        for (_, per) in self.runner_point_taxes() {
            let n = tax.get_or_insert(0_i16);
            *n = n.checked_add(per).ok_or("Score modifier limit")?;
        }
        if self.runner_point_tax != tax {
            let delta = self.runner_point_tax.unwrap_or_default() - tax.unwrap_or_default();
            let change = i32::from(delta) * self.runner.scored.len() as i32;
            self.runner.points =
                i16::try_from(i32::from(self.runner.points) + change).map_err(|_| "Point limit")?;
            self.runner_point_tax = tax;
        }
        Ok(())
    }

    pub fn runner_card_points(&self, p: &Piece) -> Option<i16> {
        p.score_points(Side::Runner)?
            .checked_sub(self.runner_point_tax.unwrap_or_default())
    }

    /// Immediate score delta before any reactions to the steal.
    pub(crate) fn steal_points(&self, p: &Piece, suppressed: bool) -> Option<i16> {
        let from = self.location_before_move(p.uid);
        let mut stolen = p.clone();
        stolen
            .apply_entry_counters(agenda_entry(Side::Runner, &from, suppressed))
            .ok()?;
        self.runner_card_points(&stolen)
    }

    pub(crate) fn faceup_points(&self) -> i16 {
        self.servers
            .iter()
            .flat_map(crate::Server::non_ice)
            .filter(|p| p.faceup && p.id.card().kind == crate::Kind::Agenda)
            .filter_map(|p| p.id.card().points)
            .sum()
    }

    pub(crate) fn extra_damage(&self, kind: Damage) -> usize {
        trace7_cards::combat::damage_bonus(
            kind,
            self.corp_agenda_text().map(|p| self.ability_print(p)),
        )
    }

    pub(crate) fn damage_observers(
        &self,
        kind: Damage,
        actor: Side,
        first_faction_trash: bool,
    ) -> Vec<crate::triggers::CorpInstruction> {
        use crate::triggers::CorpInstruction;
        use Event::*;
        let identity = |event| {
            self.matches_trigger(&self.corp.identity, event)
                .then(|| CorpInstruction::new(self.corp.identity.uid, event))
        };
        let roots = |event| {
            self.rezzed_root_observers(event)
                .map(move |p| CorpInstruction::new(p.uid, event))
        };
        let mut pending = Vec::new();
        match kind {
            Damage::Core => pending.extend(
                self.scored_observers(CoreDamageSuffered, false)
                    .map(|p| CorpInstruction::new(p.uid, CoreDamageSuffered)),
            ),
            Damage::Net => pending.extend(identity(NetDamageSuffered)),
            Damage::Meat => pending.extend(roots(MeatDamageSuffered)),
        }
        if actor == Side::Corp {
            pending.extend(identity(CorpDamageDealt));
        }
        if first_faction_trash {
            pending.extend(roots(FirstFactionTrash));
        }
        pending
    }

    pub(crate) fn scored_observers(
        &self,
        event: Event,
        this_turn: bool,
    ) -> impl Iterator<Item = &Piece> {
        self.corp_agenda_text()
            .filter(move |p| !this_turn || p.scored_turn == Some(self.serial))
            .filter(move |p| self.matches_trigger(p, event))
    }
    pub(crate) fn scored_reactions(&mut self, event: Event, this_turn: bool) -> Result<()> {
        let sources = self
            .scored_observers(event, this_turn)
            .map(|p| p.uid)
            .collect();
        self.order_triggers(event, None, sources)
    }

    pub(crate) fn forfeit(&mut self, uid: crate::Uid) -> Result<()> {
        self.forfeit_group(&[uid])
    }

    /// Check every physical copy before moving any of them. Reactions see
    /// the updated score and the whole group already removed from play.
    pub(crate) fn forfeit_group(&mut self, uids: &[crate::Uid]) -> Result<()> {
        self.forfeit_with_hq(uids, None)
    }

    pub(super) fn forfeit_with_hq(
        &mut self,
        uids: &[crate::Uid],
        hq: Option<crate::Uid>,
    ) -> Result<()> {
        let Some(&first) = uids.first() else {
            return Ok(());
        };
        let side = self.score_owner(first).ok_or("Missing forfeited card")?;
        for (i, &uid) in uids.iter().enumerate() {
            if uids[..i].contains(&uid)
                || !self
                    .player(side)
                    .forfeitable_agendas()
                    .any(|p| p.uid == uid)
            {
                return Err("Invalid forfeiture");
            }
        }
        // Snapshot the values before any agenda moves. Each reaction belongs
        // to one specific departure, including repeat uses of the same source.
        use crate::triggers::CorpInstruction;
        let identity = self.corp.identity.uid;
        let reward = definition(self.corp.identity.id)
            .and_then(|d| d.forfeit_reward)
            .filter(|_| side == Side::Corp && !self.suppressed(identity));
        let mut reactions = Vec::new();
        for &uid in uids {
            let agenda = self.piece(uid).ok_or("Missing forfeited card")?;
            let printed = side == Side::Corp && self.matches_trigger(agenda, Event::Forfeited);
            let earned = reward.and_then(|f| f(agenda.score_points(side)?));
            reactions.push((uid, printed, earned));
        }
        let mut instructions = Vec::new();
        for (uid, printed, earned) in reactions {
            let (mut p, movement) = self.remove_scored(side, uid, ScoreExit::Forfeit)?;
            p.faceup = true;
            self.player_mut(p.id.card().side).removed.push(p);
            if printed {
                instructions
                    .push(CorpInstruction::new(uid, Event::Forfeited).for_target(uid, movement));
            }
            if let Some(effect) = earned {
                instructions.push(
                    CorpInstruction::bound(identity, Event::Forfeited, effect)
                        .for_target(uid, movement),
                );
            }
        }
        if let Some(uid) = hq {
            return self.trash_hq_batch(vec![(uid, crate::state::HqTrash::Cost)], instructions);
        }
        self.queue_instructions(Event::Forfeited, None, instructions);
        Ok(())
    }

    pub(crate) fn score_owner(&self, uid: crate::Uid) -> Option<Side> {
        [Side::Corp, Side::Runner]
            .into_iter()
            .find(|&side| self.player(side).scored.iter().any(|p| p.uid == uid))
    }

    /// Spending a counter can be valuable even when the printed effect
    /// has no target. Timing and payment must consult the same sources.
    pub(crate) fn agenda_counter_income(&self) -> impl Iterator<Item = (crate::Uid, i16)> {
        self.corp_sources().filter_map(|p| {
            definition(p.id)?.modifiers.iter().find_map(|m| match *m {
                Modifier::AgendaCounterIncome(n) => Some((p.uid, n)),
                _ => None,
            })
        })
    }

    pub(crate) fn spend_agenda(&mut self, uid: crate::Uid, cost: u8) -> Result<()> {
        self.pay_agenda(uid, cost).map(drop)
    }

    pub(crate) fn pay_agenda(
        &mut self,
        uid: crate::Uid,
        cost: u8,
    ) -> Result<Option<crate::EventRef>> {
        let side = self
            .score_owner(uid)
            .or_else(|| {
                self.copied_agenda()
                    .filter(|p| p.uid == uid)
                    .map(|_| Side::Corp)
            })
            .ok_or("Missing agenda counter source")?;
        let payment =
            self.update_agenda_counters(uid, side, AgendaCounters::Change(-i16::from(cost)))?;
        if side == Side::Corp && cost > 0 {
            let income: Vec<_> = self.agenda_counter_income().collect();
            for (source, per) in income {
                let amount = per.checked_mul(i16::from(cost)).ok_or("Income limit")?;
                self.during_event(payment, |g| g.income_from(source, amount))?;
            }
        }
        Ok(payment)
    }

    /// This is the zone test for both legal offers and disabled hints.
    /// A Current has the chosen text, without the chosen card's score area.
    pub fn agenda_ability_sources(&self) -> impl Iterator<Item = &Piece> {
        [Side::Corp, Side::Runner]
            .into_iter()
            .flat_map(|side| self.scored_agendas(side).map(move |p| (p, Some(side))))
            .chain(self.copied_agenda().map(|p| (p, None)))
            .filter_map(|(p, owner)| {
                let d = definition(self.ability_print(p))?;
                (!d.abilities.is_empty() && d.agenda_abilities_apply(owner)).then_some(p)
            })
    }

    /// Point modifiers must be read before removing counters or moving the
    /// card. A new installation starts without its previous scored state.
    pub(crate) fn take_scored(&mut self, side: Side, uid: crate::Uid) -> Result<Piece> {
        self.remove_scored(side, uid, ScoreExit::Move)
            .map(|(p, _)| p)
    }

    fn remove_scored(
        &mut self,
        side: Side,
        uid: crate::Uid,
        reason: ScoreExit,
    ) -> Result<(Piece, Option<EventRef>)> {
        let (mut p, movement) = self.leave_score_area(side, uid, reason)?;
        if p.credits > 0 {
            let balance = std::mem::take(&mut p.credits);
            self.during_event(movement, |g| {
                g.retire_credits(Source::from(&p), balance, true)
            });
        }
        self.chosen_servers.retain(|(source, _)| *source != uid);
        self.named_cards.retain(|(source, _)| *source != uid);
        self.trash_hosted(uid)?;
        p.hosted_points = 0;
        p.score_value = None;
        p.scored_advancement = 0;
        p.scored_excess = 0;
        p.scored_turn = None;
        p.agenda = 0;
        p.power = 0;
        p.empty = Default::default();
        p.credit_spent = 0;
        p.clear_advancement();
        p.used = None;
        p.rezzed = false;
        p.runner_seen = false;
        Ok((p, movement))
    }

    /// Snapshot the public identity and its current point value before
    /// the card rotates, loses counters, or changes scoring side. A swap
    /// preserves the counters, whereas taking it out of play clears them.
    fn leave_score_area(
        &mut self,
        side: Side,
        uid: crate::Uid,
        reason: ScoreExit,
    ) -> Result<(Piece, Option<EventRef>)> {
        let tax = if side == Side::Runner {
            self.runner_point_tax.unwrap_or_default()
        } else {
            0
        };
        let owner = self.player_mut(side);
        let index = owner
            .scored
            .iter()
            .position(|p| p.uid == uid)
            .ok_or("Missing scored card")?;
        let value = owner.scored[index]
            .score_points(side)
            .and_then(|v| v.checked_sub(tax))
            .ok_or("Missing score value")?;
        let points = value.checked_neg().ok_or("Point limit")?;
        owner.points = owner.points.checked_add(points).ok_or("Point limit")?;
        let p = owner.scored.remove(index);
        self.lose_observer(Source::from(&p), crate::triggers::Loss::LeftZone);
        let movement = self.record_occurrence(Occurrence::ScoreLeft {
            reason,
            card: Source::from(&p),
            side,
            points,
        });
        Ok((p, movement))
    }

    pub(super) fn ice_discounts_from_agendas(&self) -> impl Iterator<Item = (&Piece, i16)> {
        self.agenda_modifiers().filter_map(|(p, m)| match m {
            Modifier::IceRezDiscountPerAgendaCounter(n) if p.agenda > 0 => Some((p, n * p.agenda)),
            _ => None,
        })
    }

    pub(crate) fn corp_clicks(&self) -> i16 {
        self.corp_sources()
            .filter_map(|p| definition(self.ability_print(p)))
            .flat_map(|d| d.modifiers)
            .fold(3, |base, m| match m {
                trace7_cards::Modifier::CorpClicks(n) => base + i16::from(*n),
                _ => base,
            })
    }

    /// A counter paid as a cost and a counter gained on scoring have the
    /// same continuous effect on points. Resolve a win before the next task.
    pub(crate) fn change_agenda_counters(
        &mut self,
        uid: crate::Uid,
        side: Side,
        delta: i16,
    ) -> Result<()> {
        self.update_agenda_counters(uid, side, AgendaCounters::Change(delta))
            .map(drop)
    }

    pub(crate) fn load_agenda_counters(
        &mut self,
        uid: crate::Uid,
        side: Side,
        amount: i16,
    ) -> Result<()> {
        // A score or steal trigger can wait behind an exchange or removal.
        // Its source in the original score area is gone. Already hosted
        // counters survive an exchange, but a pending load cannot follow
        // the physical copy into its new zone (CR 9.1.4, 1.13.13).
        if self.score_owner(uid) != Some(side) {
            return Ok(());
        }
        self.update_agenda_counters(uid, side, AgendaCounters::Load(amount))
            .map(drop)
    }

    fn update_agenda_counters(
        &mut self,
        uid: crate::Uid,
        side: Side,
        update: AgendaCounters,
    ) -> Result<Option<crate::EventRef>> {
        // Gaining an agenda counter is independent of contributing points.
        // A copied ability can place counters on its Current, in play.
        let in_play = side == Side::Corp && self.copied_agenda().is_some_and(|p| p.uid == uid);
        let player = self.player_mut(side);
        let zone = if in_play {
            &mut player.resolving
        } else {
            &mut player.scored
        };
        let card = zone
            .iter_mut()
            .find(|p| p.uid == uid)
            .ok_or("Missing agenda counter source")?;
        let before = if in_play {
            None
        } else {
            Some(card.score_points(side).ok_or("Missing score value")?)
        };
        let prior = card.agenda;
        card.agenda = match update {
            AgendaCounters::Change(delta) => prior.checked_add(delta),
            AgendaCounters::Load(n) => Some(n),
        }
        .filter(|&n| n >= 0)
        .ok_or("Invalid agenda counter total")?;
        card.empty.agenda = card.agenda == 0 && (prior > 0 || card.empty.agenda);
        if let Some(before) = before {
            let after = card.score_points(side).ok_or("Missing score value")?;
            player.points = player
                .points
                .checked_add(after - before)
                .ok_or("Point limit")?;
        }
        let source = Source::from(&*card);
        let remaining = card.agenda;
        let change = match update {
            AgendaCounters::Load(_) => self.record_agenda_load(source, prior, remaining),
            AgendaCounters::Change(delta) => {
                self.record_counter(source, CounterKind::Agenda, delta, remaining)
            }
        };
        if self.has_winning_score(side) {
            self.counter_win(side, change);
        }
        Ok(change)
    }

    pub(crate) fn add_to_score_area(
        &mut self,
        piece: Piece,
        side: Side,
        from_archives: bool,
    ) -> Result<()> {
        self.add_score_from(piece, side, from_archives.then_some(Location::Discard))
            .map(drop)
    }

    pub(crate) fn add_score_from(
        &mut self,
        piece: Piece,
        side: Side,
        from: Option<Location>,
    ) -> Result<Option<EventRef>> {
        let uid = piece.uid;
        let award = self.place_in_score_area(
            piece,
            side,
            Some(ScoreEntry {
                side,
                from_archives: from == Some(Location::Discard),
            }),
            Acquisition::Direct(from),
        )?;
        if side == Side::Runner {
            crate::runner::notify_on(self, Event::AddedToRunnerScore, Some(uid))?;
        }
        if self.has_winning_score(side) {
            self.win(side, "points");
        }
        Ok(award)
    }

    pub(crate) fn enter_score_area(
        &mut self,
        piece: Piece,
        side: Side,
        from_archives: bool,
    ) -> Result<()> {
        self.place_in_score_area(
            piece,
            side,
            Some(ScoreEntry {
                side,
                from_archives,
            }),
            Acquisition::Direct(None),
        )?;
        Ok(())
    }

    pub(super) fn award_agenda(
        &mut self,
        piece: Piece,
        side: Side,
        from: Location,
        suppressed: bool,
    ) -> Result<Option<EventRef>> {
        self.place_in_score_area(
            piece,
            side,
            agenda_entry(side, &from, suppressed),
            Acquisition::Agenda(from),
        )
    }

    fn place_in_score_area(
        &mut self,
        mut piece: Piece,
        side: Side,
        entry: Option<ScoreEntry>,
        from: Acquisition,
    ) -> Result<Option<EventRef>> {
        let previous = piece.agenda;
        if matches!(from, Acquisition::Agenda(_)) {
            piece.clear_advancement();
        }
        piece.apply_entry_counters(entry)?;
        self.add_points(piece, side, previous, from)
    }

    /// Moving between score areas is neither a new score nor a steal.
    /// Keep counters and recalculate both sides before checking for a win.
    pub(crate) fn swap_scores(&mut self, corp: crate::Uid, runner: crate::Uid) -> Result<()> {
        let (mut outgoing, _) = self.leave_score_area(Side::Corp, corp, ScoreExit::Exchange)?;
        let (mut incoming, _) = self.leave_score_area(Side::Runner, runner, ScoreExit::Exchange)?;
        for p in [&mut incoming, &mut outgoing] {
            p.used = None;
            p.scored_turn = None;
            self.chosen_servers.retain(|(uid, _)| *uid != p.uid);
            self.named_cards.retain(|(uid, _)| *uid != p.uid);
        }
        self.enter_score_area(outgoing, Side::Runner, false)?;
        self.enter_score_area(incoming, Side::Corp, false)?;
        self.refresh_runner_points()?;
        for side in [self.active, self.active.other()] {
            if self.has_winning_score(side) {
                self.win(side, "points");
                break;
            }
        }
        Ok(())
    }

    fn add_points(
        &mut self,
        piece: Piece,
        side: Side,
        previous: i16,
        from: Acquisition,
    ) -> Result<Option<EventRef>> {
        let points = match side {
            Side::Corp => piece.score_points(side),
            Side::Runner => self.runner_card_points(&piece),
        }
        .ok_or("Missing score value")?;
        let player = self.player_mut(side);
        let prior = player.points;
        player.points = prior.checked_add(points).ok_or("Point limit")?;
        let card = Source::from(&piece);
        let remaining = piece.agenda;
        player.scored.push(piece);
        let crosses = prior < self.goal_for(side) && self.has_winning_score(side);
        let award = crosses.then(|| match &from {
            Acquisition::Agenda(location) => crate::Finish::Agenda {
                source: card.print,
                from: location.clone(),
                previous: prior,
            },
            Acquisition::Direct(_) => crate::Finish::Other,
        });
        let movement = self.record_occurrence(match from {
            Acquisition::Agenda(from) => Occurrence::Scored {
                card,
                side,
                points,
                from,
            },
            Acquisition::Direct(from) => Occurrence::AddedToScore {
                card,
                side,
                points,
                from,
            },
        });
        // A printed award can have initial agenda counters. Its receipt is
        // the score/steal itself, before the later counter annotation.
        if let Some(award) = award {
            self.point_crossing(side, award, movement);
        }
        self.record_counter_on(
            movement,
            card,
            CounterKind::Agenda,
            remaining - previous,
            remaining,
        );
        Ok(movement)
    }
}
