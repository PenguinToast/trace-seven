//! Bridge from an authenticated, physical source into the card API.
//! Each choice follows the normal action, payment and trigger pipeline.
use crate::{
    Action, Effect, Event, Game, Piece, Result, Side, Uid, definition, effects::Task, pay, run,
};
use trace7_cards::behavior::{
    Actions, Branch, Context, Damage, DamageReport, Decision, Price, Stats,
};
use trace7_catalog::Scope;

impl Game {
    pub(crate) fn stats(&self) -> Stats {
        Stats {
            core: self.runner.core,
            grip: self.runner.hand.len(),
            tags: self.runner.tags,
            runner_credits: self.runner.credits,
            threat: self.corp.points.max(self.runner.points),
            scored_this_turn: self.scored_points,
        }
    }

    fn card_instruction(
        &self,
        uid: Uid,
        event: Event,
        owner: Side,
        respondent: Option<Side>,
    ) -> Result<(Context, Decision)> {
        let piece = self.piece(uid).ok_or("Missing source")?;
        if piece.id.card().side != owner {
            return Err("Wrong card owner");
        }
        let hook = definition(piece.id)
            .and_then(|card| card.callback(event))
            .ok_or("Unrecognized card instruction")?;
        let facts = Context {
            stats: self.stats(),
            advancement: piece.advancement.max(0) as usize,
            skip_ineffective: respondent.is_none() && !self.manual_windows[owner as usize],
        };
        let decision = hook(&facts);
        // The controller can ask the other seat to pay. Never let a stale
        // checkpoint authorize the controller to answer that question.
        if let Some(seat) = respondent {
            let expected = match &decision {
                Decision::Choose(choice) => choice.side,
                Decision::Name { .. } => owner,
                _ => return Err("No pending choice for this card"),
            };
            if expected != seat {
                return Err("Wrong seat for card decision");
            }
        }
        Ok((facts, decision))
    }

    pub(crate) fn public_question(&self, uid: Uid, event: Event) -> bool {
        use trace7_cards::behavior::Label;
        let Ok((_, Decision::Choose(choice))) = self.card_instruction(uid, event, Side::Corp, None)
        else {
            return false;
        };
        choice.side == Side::Corp
            && [choice.yes, choice.no].iter().all(|branch| {
                matches!(branch.label, Label::Preview(_)) && self.can_pay(choice.side, branch.price)
            })
    }

    pub(crate) fn decision_for(&self, uid: Uid, event: Event) -> Result<Decision> {
        if event == Event::ApproachIce && run::ice_preview(self) == Some(uid) {
            return self
                .card_instruction(uid, event, Side::Corp, None)
                .map(|(_, decision)| decision);
        }
        let prompt = self
            .prompt
            .filter(|p| p.source == uid && p.effect == Effect::Resolve(event))
            .ok_or("Missing card decision")?;
        self.card_instruction(uid, event, prompt.owner, Some(self.side))
            .map(|(_, decision)| decision)
    }

    pub(crate) fn card_options(&self, uid: Uid, event: Event, out: &mut Vec<Action>) {
        match self.decision_for(uid, event) {
            Ok(Decision::Choose(choice)) => {
                for yes in [true, false] {
                    if self.can_pay(choice.side, choice.branch(yes).price) {
                        out.push(Action::Answer(yes));
                    }
                }
            }
            Ok(Decision::Name { .. }) => {
                if let Ok(pool) = Scope::solo(self.pool_version, &self.formats[0], &self.formats[1])
                {
                    out.extend(pool.nameable(false).iter().copied().map(Action::Name));
                }
            }
            _ => (),
        }
    }

    fn can_pay(&self, side: Side, price: Price) -> bool {
        let player = self.player(side);
        let credits = if side == Side::Runner {
            pay::ordinary(self)
        } else {
            player.credits
        };
        price.credits >= 0 && credits >= price.credits && player.clicks >= price.clicks
    }

    pub(crate) fn resolve_card(
        &mut self,
        owner: Side,
        source: Uid,
        event: Event,
        answer: Option<(Side, Action)>,
    ) -> Result<()> {
        let (facts, decision) =
            self.card_instruction(source, event, owner, answer.as_ref().map(|(side, _)| *side))?;
        let effect = Effect::Resolve(event);
        let mut context = Resolution {
            source,
            owner,
            event,
            before: self.queue.len(),
            facts,
            game: self,
        };
        match (decision, answer.map(|(_, action)| action)) {
            (Decision::Done, None) => Ok(()),
            (Decision::Apply(run), None) => run(&mut context),
            (Decision::Name { .. }, None) => context.game.ask(owner, owner, source, effect),
            (Decision::Name { then, .. }, Some(Action::Name(id))) => then(&mut context, id),
            (Decision::Choose(choice), None) => {
                let side = choice.side;
                match (
                    context.game.can_pay(side, choice.yes.price),
                    context.game.can_pay(side, choice.no.price),
                ) {
                    (true, true) => context.game.ask(side, owner, source, effect),
                    (false, true) => context.commit(side, &choice.no),
                    (true, false) => context.commit(side, &choice.yes),
                    _ => Err("No payable choice"),
                }
            }
            (Decision::Choose(choice), Some(Action::Answer(yes))) => {
                context.commit(choice.side, choice.branch(yes))
            }
            _ => Err("Unexpected card answer"),
        }
    }
}

struct Resolution<'a> {
    game: &'a mut Game,
    source: Uid,
    owner: Side,
    event: Event,
    before: usize,
    facts: Context,
}

impl Resolution<'_> {
    fn commit(&mut self, side: Side, branch: &Branch) -> Result<()> {
        let price = branch.price;
        if !self.game.can_pay(side, price) {
            return Err("Choice is no longer affordable");
        }
        if side == Side::Runner {
            pay::debit(self.game, price.credits)?;
        } else {
            self.game.pay(side, price.credits)?;
        }
        self.game.spend(side, price.clicks)?;
        (branch.resolve)(self)
    }

    fn detach(&mut self) -> Result<Piece> {
        let game = &mut self.game;
        if game
            .run
            .as_ref()
            .is_some_and(|run| run.access == Some(self.source))
        {
            run::finish_access(game, self.source)?;
        }
        let mut piece = game.detach(self.source)?;
        piece.rezzed = false;
        piece.faceup = true;
        Ok(piece)
    }
}

impl Actions for Resolution<'_> {
    fn context(&self) -> Context {
        self.facts
    }

    fn in_unprotected_root(&self) -> bool {
        self.game
            .servers
            .iter()
            .any(|s| s.ice.is_empty() && s.root.iter().any(|p| p.uid == self.source))
    }

    fn queue(&mut self, effects: &[Effect]) -> Result<()> {
        self.game
            .enqueue(self.owner, self.source, Some(self.event), effects);
        Ok(())
    }

    fn deal_damage(&mut self, amount: usize, kind: Damage) -> Result<DamageReport> {
        self.game.deal_damage(amount, kind)
    }

    fn reveal_source(&mut self) -> Result<()> {
        let p = self.game.piece_mut(self.source).ok_or("Missing source")?;
        p.runner_seen = true;
        let id = p.id;
        self.game.revealed.push(id);
        Ok(())
    }

    fn trash_source(&mut self) -> Result<()> {
        self.game.trash(self.source)
    }

    fn trash_attacked_root(&mut self) -> Result<()> {
        let game = &mut self.game;
        let run = game.run.as_ref().ok_or("Missing run")?;
        let Some(site) = game.server(&run.server) else {
            return Ok(());
        };
        // All targets leave before any resulting reaction or server cleanup.
        let targets: Vec<_> = site
            .root
            .iter()
            .filter(|p| self.owner != Side::Runner || !game.runner_trash_blocked(p))
            .map(|p| p.uid)
            .collect();
        for uid in targets {
            game.trash_installed(Some(self.owner), uid)?;
        }
        Ok(())
    }

    fn tag(&mut self, count: u8) -> Result<()> {
        self.game.tag(count)
    }

    fn remove_tags(&mut self, count: u8) -> Result<()> {
        self.game.runner.tags = self
            .game
            .runner
            .tags
            .checked_sub(count)
            .ok_or("Missing tag")?;
        Ok(())
    }

    fn spend_advancement(&mut self, count: u8) -> Result<()> {
        self.game
            .piece_mut(self.source)
            .ok_or("Missing source")?
            .spend_advancement(count)
    }

    fn gain_clicks(&mut self, side: Side, count: u8) -> Result<()> {
        self.game.gain_clicks(side, count)
    }

    fn prevent_scoring_this_turn(&mut self) {
        self.game.scoring_blocked = true;
    }

    fn add_to_score(&mut self, side: Side, points: i16) -> Result<()> {
        let from_archives = self.game.corp.discard.iter().any(|p| p.uid == self.source);
        let mut piece = self.detach()?;
        // Adding a card directly does not count as scoring or stealing.
        piece.score_value = Some(points);
        self.game.enter_score_area(piece, side, from_archives)?;
        if self.game.player(side).points >= self.game.goal {
            self.game.win(side, "points");
        }
        Ok(())
    }

    fn remove_agenda_counters(&mut self, side: Side, count: i16) -> Result<()> {
        let player = self.game.player_mut(side);
        let card = player
            .scored
            .iter_mut()
            .find(|p| p.uid == self.source)
            .ok_or("Missing scored card")?;
        if count < 0 || count > card.agenda {
            return Err("Insufficient agenda counters");
        }
        let before = card.score_points(side).ok_or("Missing score value")?;
        card.agenda -= count;
        let after = card.score_points(side).ok_or("Missing score value")?;
        player.points = player
            .points
            .checked_add(after - before)
            .ok_or("Point limit")?;
        if player.points >= self.game.goal {
            self.game.win(side, "points");
        }
        Ok(())
    }

    fn remove_from_game(&mut self) -> Result<()> {
        let piece = self.detach()?;
        self.game
            .player_mut(piece.id.card().side)
            .removed
            .push(piece);
        Ok(())
    }

    fn repeat(&mut self) {
        // Nested effects finish before returning to this instruction.
        if self.game.winner.is_none() {
            self.game.queue.insert(
                self.before,
                Task::Apply {
                    owner: self.owner,
                    source: self.source,
                    subject: None,
                    event: Some(self.event),
                    effect: Effect::Resolve(self.event),
                },
            );
        }
    }
}
