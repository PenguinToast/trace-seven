//! Adjust the public score as soon as a card joins the score area or
//! its agenda counters change, before later reactions can resolve.
use crate::{Game, Piece, Result, Side, definition};
use trace7_cards::behavior::{Damage, ScoreEntry, Scoring};
use trace7_cards::{Event, Modifier};

#[cfg(test)]
mod tests;

impl Piece {
    fn scoring(&self) -> Option<&'static Scoring> {
        definition(self.id)?.scoring
    }

    pub(crate) fn score_active(&self, side: Side) -> bool {
        self.scoring()
            .map_or(side == Side::Corp && self.agenda > 0, |rule| {
                (rule.active)(side, self.agenda)
            })
    }

    pub(crate) fn score_points(&self, side: Side) -> Option<i16> {
        let base = self.score_value.or(self.id.card().points)?;
        Some(
            self.scoring()
                .map_or(base, |rule| rule.value(side, self.agenda, base)),
        )
    }
}

impl Game {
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
        for &uid in uids {
            let mut p = self.take_scored(side, uid)?;
            p.faceup = true;
            self.player_mut(p.id.card().side).removed.push(p);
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
        self.change_agenda_counters(uid, side, -i16::from(cost))
    }

    pub(crate) fn scored_sources(&self) -> impl Iterator<Item = &Piece> {
        [Side::Corp, Side::Runner].into_iter().flat_map(|side| {
            self.player(side).scored.iter().filter(move |p| {
                definition(p.id)
                    .is_some_and(|d| !d.abilities.is_empty() && d.abilities_in_score(side))
            })
        })
    }

    /// Point modifiers must be read before removing counters or moving the
    /// card. A new installation starts without its previous scored state.
    pub(crate) fn take_scored(&mut self, side: Side, uid: crate::Uid) -> Result<Piece> {
        let owner = self.player_mut(side);
        let index = owner
            .scored
            .iter()
            .position(|p| p.uid == uid)
            .ok_or("Missing scored card")?;
        let mut p = owner.scored.remove(index);
        owner.points -= p.score_points(side).ok_or("Missing score value")?;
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
        self.corp
            .scored
            .iter()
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
        let goal = self.goal_for(side);
        let player = self.player_mut(side);
        let card = player
            .scored
            .iter_mut()
            .find(|p| p.uid == uid)
            .ok_or("Missing scored card")?;
        let before = card.score_points(side).ok_or("Missing score value")?;
        card.agenda = card
            .agenda
            .checked_add(delta)
            .filter(|&n| n >= 0)
            .ok_or("Invalid agenda counter total")?;
        let after = card.score_points(side).ok_or("Missing score value")?;
        player.points = player
            .points
            .checked_add(after - before)
            .ok_or("Point limit")?;
        if player.points >= goal {
            self.win(side, "points");
        }
        Ok(())
    }

    pub(crate) fn enter_score_area(
        &mut self,
        mut piece: Piece,
        side: Side,
        from_archives: bool,
    ) -> Result<()> {
        if let Some(rule) = piece.scoring() {
            let n = (rule.added_counters)(ScoreEntry {
                side,
                from_archives,
            });
            piece.agenda = piece.agenda.checked_add(n).ok_or("Agenda counter limit")?;
        }
        let points = piece.score_points(side).ok_or("Missing score value")?;
        let player = self.player_mut(side);
        player.points = player.points.checked_add(points).ok_or("Point limit")?;
        player.scored.push(piece);
        Ok(())
    }
}
