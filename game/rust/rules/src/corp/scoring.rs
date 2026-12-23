//! Adjust the public score as soon as a card joins the score area or
//! its agenda counters change, before later reactions can resolve.
use crate::{
    CounterKind, Game, Location, Occurrence, Piece, Result, ScoreExit, Side, Source, definition,
};
use trace7_cards::behavior::{Damage, ScoreEntry, Scoring};
use trace7_cards::{Event, Modifier};

#[cfg(test)]
mod tests;

impl Piece {
    fn scoring(&self) -> Option<&'static Scoring> {
        definition(self.id)?.scoring
    }

    pub(crate) fn score_active(&self, side: Side, pool: u8) -> bool {
        self.scoring()
            .map_or(side == Side::Corp && self.agenda > 0, |rule| {
                rule.active_at(side, self.agenda, pool)
            })
    }

    pub(crate) fn score_points(&self, side: Side, pool: u8) -> Option<i16> {
        let base = self.score_value.or(self.id.card().points)?;
        Some(
            self.scoring()
                .map_or(base, |rule| rule.value(side, self.agenda, base, pool)),
        )
    }
}

impl Game {
    /// Recompute only when an active source could have left play, or its
    /// server's text may have been suppressed. Preserve external puzzle
    /// points and the printed values of individual cards across a swap.
    pub(crate) fn refresh_runner_points(&mut self) -> Result<()> {
        let mut tax = None;
        for p in self
            .servers
            .iter()
            .flat_map(|s| &s.root)
            .filter(|p| p.rezzed)
        {
            let Some(d) = definition(p.id) else { continue };
            for &modifier in d.modifiers {
                if let trace7_cards::Modifier::RunnerPointTax(per) = modifier {
                    let n = tax.get_or_insert(0_i16);
                    if !self.suppressed(p.uid) {
                        *n = n.checked_add(per).ok_or("Score modifier limit")?;
                    }
                }
            }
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

    pub(crate) fn runner_card_points(&self, p: &Piece) -> Option<i16> {
        p.score_points(Side::Runner, self.pool_version)?
            .checked_sub(self.runner_point_tax.unwrap_or_default())
    }

    pub(crate) fn faceup_points(&self) -> i16 {
        self.servers
            .iter()
            .flat_map(|s| &s.root)
            .filter(|p| p.faceup && p.id.card().kind == crate::Kind::Agenda)
            .filter_map(|p| p.id.card().points)
            .sum()
    }

    pub(crate) fn extra_damage(&self, kind: Damage) -> usize {
        if kind != Damage::Meat {
            return 0;
        }
        self.corp
            .scored
            .iter()
            .filter_map(|p| definition(p.id))
            .flat_map(|d| d.modifiers)
            .filter_map(|m| match m {
                Modifier::MeatDamageBonus(n) => Some(usize::from(*n)),
                _ => None,
            })
            .sum()
    }

    pub(crate) fn after_damage(&mut self, kind: Damage) -> Result<()> {
        if kind == Damage::Core {
            self.scored_reactions(Event::CoreDamageSuffered, false)?;
        } else if kind == Damage::Net {
            self.trigger(self.corp.identity.uid, Event::NetDamageSuffered)?;
        }
        Ok(())
    }

    pub(crate) fn scored_reactions(&mut self, event: Event, this_turn: bool) -> Result<()> {
        let sources = self
            .corp
            .scored
            .iter()
            .filter(|p| !this_turn || p.scored_turn == Some(self.serial))
            .filter(|p| self.matches_trigger(p, event))
            .map(|p| p.uid)
            .collect();
        self.order_triggers(event, sources, Vec::new())
    }

    pub(crate) fn forfeit(&mut self, uid: crate::Uid) -> Result<()> {
        self.forfeit_group(&[uid])
    }

    /// Check every physical copy before moving any of them. Reactions see
    /// the updated score and the whole group already removed from play.
    pub(crate) fn forfeit_group(&mut self, uids: &[crate::Uid]) -> Result<()> {
        let Some(&first) = uids.first() else {
            return Ok(());
        };
        let side = self.score_owner(first).ok_or("Missing forfeited card")?;
        for (i, &uid) in uids.iter().enumerate() {
            if self.score_owner(uid) != Some(side) || uids[..i].contains(&uid) {
                return Err("Invalid forfeiture");
            }
        }
        let identity = self.corp.identity.uid;
        let mut rewards = Vec::new();
        if side == Side::Corp
            && let Some(reward) = definition(self.corp.identity.id).and_then(|d| d.forfeit_reward)
            && !self.suppressed(identity)
        {
            // Snapshot all values before any cards are removed, even for a group.
            for &uid in uids {
                let value = self
                    .piece(uid)
                    .and_then(|p| p.score_points(side, self.pool_version))
                    .unwrap_or(0);
                rewards.extend(reward(value));
            }
        }
        for &uid in uids {
            let mut p = self.remove_scored(side, uid, ScoreExit::Forfeit)?;
            p.faceup = true;
            self.player_mut(p.id.card().side).removed.push(p);
        }
        if !rewards.is_empty() {
            self.effects(side, identity, &rewards)?;
        }
        for &uid in uids.iter().rev() {
            self.trigger(uid, crate::Event::Forfeited)?;
        }
        Ok(())
    }

    pub(crate) fn score_owner(&self, uid: crate::Uid) -> Option<Side> {
        [Side::Corp, Side::Runner]
            .into_iter()
            .find(|&side| self.player(side).scored.iter().any(|p| p.uid == uid))
    }

    pub(crate) fn spend_agenda(&mut self, uid: crate::Uid, cost: u8) -> Result<()> {
        let side = self.score_owner(uid).ok_or("Missing scored card")?;
        self.change_agenda_counters(uid, side, -i16::from(cost))?;
        if side == Side::Corp && cost > 0 {
            let income: Vec<_> = self
                .corp_sources()
                .filter_map(|p| {
                    definition(p.id)?.modifiers.iter().find_map(|m| match *m {
                        trace7_cards::Modifier::AgendaCounterIncome(n) => Some((p.uid, n)),
                        _ => None,
                    })
                })
                .collect();
            for (source, per) in income {
                self.card_gain(
                    source,
                    side,
                    per.checked_mul(i16::from(cost)).ok_or("Income limit")?,
                )?;
            }
        }
        Ok(())
    }

    pub(crate) fn scored_sources(&self) -> impl Iterator<Item = &Piece> {
        [Side::Corp, Side::Runner]
            .into_iter()
            .flat_map(move |side| {
                self.player(side).scored.iter().filter(move |p| {
                    definition(p.id).is_some_and(|d| {
                        !d.abilities.is_empty() && d.abilities_in_score(side, self.pool_version)
                    })
                })
            })
    }

    /// Point modifiers must be read before removing counters or moving the
    /// card. A new installation starts without its previous scored state.
    pub(crate) fn take_scored(&mut self, side: Side, uid: crate::Uid) -> Result<Piece> {
        self.remove_scored(side, uid, ScoreExit::Move)
    }

    fn remove_scored(&mut self, side: Side, uid: crate::Uid, reason: ScoreExit) -> Result<Piece> {
        let mut p = self.leave_score_area(side, uid, reason)?;
        self.chosen_servers.retain(|(source, _)| *source != uid);
        self.named_cards.retain(|(source, _)| *source != uid);
        p.score_value = None;
        p.scored_advancement = 0;
        p.scored_turn = None;
        p.agenda = 0;
        p.credits = 0;
        p.power = 0;
        p.power_spent = false;
        p.clear_advancement();
        p.used = None;
        p.rezzed = false;
        p.runner_seen = false;
        Ok(p)
    }

    /// Snapshot the public identity and its current point value before
    /// the card rotates, loses counters, or changes scoring side. A swap
    /// preserves the counters, whereas taking it out of play clears them.
    fn leave_score_area(
        &mut self,
        side: Side,
        uid: crate::Uid,
        reason: ScoreExit,
    ) -> Result<Piece> {
        let tax = if side == Side::Runner {
            self.runner_point_tax.unwrap_or_default()
        } else {
            0
        };
        let pool = self.pool_version;
        let owner = self.player_mut(side);
        let index = owner
            .scored
            .iter()
            .position(|p| p.uid == uid)
            .ok_or("Missing scored card")?;
        let value = owner.scored[index]
            .score_points(side, pool)
            .and_then(|v| v.checked_sub(tax))
            .ok_or("Missing score value")?;
        let points = value.checked_neg().ok_or("Point limit")?;
        owner.points = owner.points.checked_add(points).ok_or("Point limit")?;
        let p = owner.scored.remove(index);
        self.record_occurrence(Occurrence::ScoreLeft {
            reason,
            card: Source::from(&p),
            side,
            points,
        });
        Ok(p)
    }

    pub(crate) fn ice_discount_from_agendas(&self) -> i16 {
        self.corp
            .scored
            .iter()
            .filter(|p| p.agenda > 0)
            .map(|p| {
                definition(p.id)
                    .into_iter()
                    .flat_map(|d| d.modifiers)
                    .filter_map(|m| match m {
                        trace7_cards::Modifier::IceRezDiscountPerAgendaCounter(n) => {
                            Some(n * p.agenda)
                        }
                        _ => None,
                    })
                    .sum::<i16>()
            })
            .sum()
    }

    pub(crate) fn corp_clicks(&self) -> i16 {
        self.corp_sources()
            .filter_map(|p| definition(p.id))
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
        let pool = self.pool_version;
        let player = self.player_mut(side);
        let card = player
            .scored
            .iter_mut()
            .find(|p| p.uid == uid)
            .ok_or("Missing scored card")?;
        let before = card.score_points(side, pool).ok_or("Missing score value")?;
        card.agenda = card
            .agenda
            .checked_add(delta)
            .filter(|&n| n >= 0)
            .ok_or("Invalid agenda counter total")?;
        let after = card.score_points(side, pool).ok_or("Missing score value")?;
        player.points = player
            .points
            .checked_add(after - before)
            .ok_or("Point limit")?;
        let source = Source::from(&*card);
        let remaining = card.agenda;
        self.record_counter(source, CounterKind::Agenda, delta, remaining);
        if self.has_winning_score(side) {
            self.win(side, "points");
        }
        Ok(())
    }

    pub(crate) fn add_to_score_area(
        &mut self,
        piece: Piece,
        side: Side,
        from_archives: bool,
    ) -> Result<()> {
        let uid = piece.uid;
        self.enter_score_area(piece, side, from_archives)?;
        if side == Side::Runner {
            crate::runner::notify_on(self, Event::AddedToRunnerScore, Some(uid))?;
        }
        if self.has_winning_score(side) {
            self.win(side, "points");
        }
        Ok(())
    }

    pub(crate) fn enter_score_area(
        &mut self,
        piece: Piece,
        side: Side,
        from_archives: bool,
    ) -> Result<()> {
        self.place_in_score_area(piece, side, from_archives, None)
    }

    pub(super) fn award_agenda(&mut self, piece: Piece, side: Side, from: Location) -> Result<()> {
        self.place_in_score_area(piece, side, from == Location::Discard, Some(from))
    }

    fn place_in_score_area(
        &mut self,
        mut piece: Piece,
        side: Side,
        from_archives: bool,
        from: Option<Location>,
    ) -> Result<()> {
        let previous = piece.agenda;
        if let Some(rule) = piece.scoring() {
            let n = (rule.added_counters)(ScoreEntry {
                side,
                from_archives,
            });
            piece.agenda = piece.agenda.checked_add(n).ok_or("Agenda counter limit")?;
        }
        self.add_points(piece, side, previous, from)
    }

    /// Moving between score areas is neither a new score nor a steal.
    /// Keep counters and recalculate both sides before checking for a win.
    pub(crate) fn swap_scores(&mut self, corp: crate::Uid, runner: crate::Uid) -> Result<()> {
        let mut outgoing = self.leave_score_area(Side::Corp, corp, ScoreExit::Exchange)?;
        let mut incoming = self.leave_score_area(Side::Runner, runner, ScoreExit::Exchange)?;
        for p in [&mut incoming, &mut outgoing] {
            p.used = None;
            p.scored_turn = None;
            self.chosen_servers.retain(|(uid, _)| *uid != p.uid);
            self.named_cards.retain(|(uid, _)| *uid != p.uid);
        }
        let previous = outgoing.agenda;
        self.add_points(outgoing, Side::Runner, previous, None)?;
        let previous = incoming.agenda;
        self.add_points(incoming, Side::Corp, previous, None)?;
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
        from: Option<Location>,
    ) -> Result<()> {
        let points = match side {
            Side::Corp => piece.score_points(side, self.pool_version),
            Side::Runner => self.runner_card_points(&piece),
        }
        .ok_or("Missing score value")?;
        let player = self.player_mut(side);
        player.points = player.points.checked_add(points).ok_or("Point limit")?;
        let card = Source::from(&piece);
        let remaining = piece.agenda;
        player.scored.push(piece);
        self.record_occurrence(match from {
            Some(from) => Occurrence::Scored {
                card,
                side,
                points,
                from,
            },
            None => Occurrence::AddedToScore { card, side, points },
        });
        self.record_counter(card, CounterKind::Agenda, remaining - previous, remaining);
        Ok(())
    }
}
