//! Bridge from an authenticated, physical source into the card API.
//! Each choice follows the normal action, payment and trigger pipeline.
use crate::{Action, Effect, Event, Game, Piece, Result, Side, Uid, definition, pay, run};
use trace7_cards::behavior::{
    Actions, AfterCounters, Branch, Context, Damage, Decision, HandCard, Payment, RevealBy, Stats,
};
use trace7_catalog::{Kind, PrintId};

impl Game {
    /// A threat check only needs the scores, even when evaluating an entire menu.
    pub fn threat(&self) -> i16 {
        self.corp.points.max(self.runner.points)
    }

    pub fn stats(&self) -> Stats {
        let tags = self.tag_status();
        Stats {
            archives: self.corp.discard.len(),
            corp_turn: self.active == Side::Corp,
            corp_income: self.corp_income,
            unbroken_rows: self
                .run
                .as_ref()
                .map_or(0, |r| r.subs.iter().filter(|s| !s.broken).count()),
            corp_action_phase: self.active == Side::Corp
                && matches!(self.phase, crate::Phase::Action | crate::Phase::Response),
            core: self.runner.core,
            grip: self.runner.hand.len(),
            hq: self.corp.hand.len(),
            tagged: tags.tagged,
            effective_tags: tags.effective,
            removable_tags: tags.physical,
            bad_pub: self.bad_pub,
            runner_installed: self.rig.len(),
            corp_credits: self.corp.credits,
            runner_credits: self.runner.credits,
            runner_scored: self.runner.scored.len(),
            runner_clicks: self.runner.clicks,
            successful_run: !self.successful.is_empty(),
            threat: self.threat(),
            scored_this_turn: self.scored_points,
            stolen_last_turn: self.last_stolen_points,
        }
    }

    pub(crate) fn in_unprotected_root(&self, source: Uid) -> bool {
        self.servers
            .iter()
            .any(|s| s.ice.is_empty() && s.root.iter().any(|p| p.uid == source))
    }

    /// Preview guards inspect public facts, without invoking the card callback.
    pub(crate) fn card_context(&self, piece: &crate::Piece, event: Event) -> Context {
        let uid = piece.uid;
        Context {
            scored_subject: None,
            unprotected_root: self.in_unprotected_root(uid),
            attacked_root_size: self.attacked_root_size(),
            approach_bypass_cost: if event == Event::ApproachRezzedIce {
                self.run
                    .as_ref()
                    .and_then(|r| run::strength(self, r.ice?))
                    .map(|s| s.max(0))
                    .filter(|&cost| cost <= crate::pay::ability(self, uid))
            } else {
                None
            },
            encountered: self
                .run
                .as_ref()
                .and_then(|r| self.piece(r.ice?))
                .filter(|p| p.rezzed)
                .map(|p| (p.uid, p.id)),
            face: piece.face,
            available: self.trigger_available(uid, event),
            stats: self.stats(),
            viruses: self.viruses(piece),
            power: piece.power,
            cannot_pay_tag: self.cannot_pay_tag(),
            title_protected_before: self.protected_titles.iter().any(|&(id, _)| id == piece.id),
            can_jack_out: self
                .run
                .as_ref()
                .is_some_and(|r| !r.jack_locked() && r.can_afford_exit(self)),
            can_bypass: event == Event::Encountered && run::can_bypass(self, uid),
            breached_target: self.run.as_ref().is_some_and(|r| r.breached_target),
            ice_rezzed: self.runner_state.ice_rezzed,
            rd_size: self.corp.deck.len(),
            rd_accessed: self
                .run
                .as_ref()
                .map_or(0, |r| i16::try_from(r.rd_accessed).unwrap_or(i16::MAX)),
            stole_during_run: self.run.as_ref().is_some_and(|r| r.stolen),
            physical_advancement: piece.advancement.max(0) as usize,
            advancement: if event == Event::Scored {
                piece.scored_advancement
            } else {
                // A callback reads the same effective count as printed
                // subroutines. Paying costs still spends real counters.
                self.advancement(piece)
            }
            .max(0) as usize,
            rezzed: piece.rezzed,
            access_at_limit: matches!(event, Event::HqBreach | Event::RdBreach)
                && self.run.as_ref().is_some_and(|r| {
                    let size = match r.breach_server() {
                        "hq" => self.corp.hand.len(),
                        "rd" => self.corp.deck.len(),
                        _ => return true,
                    };
                    r.one_other.is_some()
                        || r.access_limit.is_some()
                        || run::remaining(self) >= size
                }),
            trace_base: if event == Event::BeforeTrace {
                crate::trace::pending(self)
            } else {
                None
            },
        }
    }

    pub(crate) fn card_instruction(
        &self,
        uid: Uid,
        event: Event,
        owner: Side,
        respondent: Option<Side>,
    ) -> Result<(Context, Decision)> {
        self.card_instruction_on(uid, event, owner, respondent, None)
    }

    fn card_instruction_on(
        &self,
        uid: Uid,
        event: Event,
        owner: Side,
        respondent: Option<Side>,
        subject: Option<Uid>,
    ) -> Result<(Context, Decision)> {
        let piece = self.piece(uid).ok_or("Missing source")?;
        if piece.id.card().side != owner {
            return Err("Wrong card owner");
        }
        let print = if event == crate::Event::Subroutine {
            self.instruction_print(uid).unwrap_or(piece.id)
        } else {
            self.ability_print(piece)
        };
        let hook = definition(print)
            .and_then(|card| card.callback(event))
            .ok_or("Unrecognized card instruction")?;
        let mut facts = self.card_context(piece, event);
        facts.scored_subject = subject.and_then(|uid| {
            let side = self.score_owner(uid)?;
            let card = self.public_piece(uid)?;
            Some(trace7_cards::behavior::ScoredSubject {
                uid,
                side,
                print: card.id,
            })
        });
        let decision = hook(&facts);
        // The controller can ask the other seat to pay. Never let a stale
        // checkpoint authorize the controller to answer that question.
        if let Some(seat) = respondent {
            let expected = match &decision {
                Decision::Choose(choice) => choice.side,
                Decision::Name { .. }
                | Decision::FromHand { .. }
                | Decision::AssignServer
                | Decision::CardType { .. }
                | Decision::Identity { .. } => owner,
                _ => return Err("No pending choice for this card"),
            };
            if expected != seat {
                return Err("Wrong seat for card decision");
            }
        }
        Ok((facts, decision))
    }

    pub(crate) fn public_question(&self, uid: Uid, event: Event) -> bool {
        let Some(question) = self
            .piece(uid)
            .and_then(|p| crate::StartQuestion::for_card(self, p, event))
        else {
            return false;
        };
        if question.instruction() != crate::Effect::Resolve(event) {
            return false;
        }
        let Ok((_, Decision::Choose(choice))) = self.card_instruction(uid, event, Side::Corp, None)
        else {
            return false;
        };
        choice.side == Side::Corp
            && [choice.yes, choice.no]
                .iter()
                .all(|branch| self.can_pay(choice.side, uid, branch))
    }

    pub fn decision_for(&self, uid: Uid, event: Event) -> Result<Decision> {
        let preview = match event {
            Event::ApproachIce => run::ice_preview(self) == Some(uid),
            Event::TurnStarted
            | Event::DiscardEnded
            | Event::RunnerActionPhaseEnded
            | Event::TurnEnded
                if self.prompt.is_none() =>
            {
                self.start_question()
                    .or_else(|| self.start_answer().map(|a| a.question))
                    .is_some_and(|q| {
                        q.source == uid
                            && q.event == event
                            && !matches!(q.key, trace7_cards::TurnQuestion::Instruction(_))
                    })
            }
            _ => false,
        };
        if preview {
            if let Some(choice) = self
                .piece(uid)
                .and_then(|p| definition(self.ability_print(p)))
                .and_then(|card| card.preview_choice(event))
            {
                return Ok(Decision::Choose(choice));
            }
            return self
                .card_instruction(
                    uid,
                    event,
                    if event != Event::ApproachIce {
                        self.active
                    } else {
                        Side::Corp
                    },
                    None,
                )
                .map(|(_, decision)| decision);
        }
        let prompt = self
            .prompt
            .filter(|p| p.source == uid && p.effect == Effect::Resolve(event))
            .ok_or("Missing card decision")?;
        self.card_instruction_on(uid, event, prompt.owner, Some(self.side), prompt.subject)
            .map(|(_, decision)| decision)
    }

    fn identity_options(&self, eligible: fn(PrintId, PrintId) -> bool) -> Result<Vec<PrintId>> {
        let pool = self.pool_scope().map_err(|_| "Unknown saved card pool")?;
        let current = self.runner.identity.id;
        Ok(pool
            .all()
            .iter()
            .copied()
            .filter(|&id| {
                id.card().kind == Kind::Identity
                    && id.card().side == Side::Runner
                    && definition(id).is_some()
                    && eligible(current, id)
            })
            .collect())
    }

    fn hand_options(
        &self,
        owner: Side,
        eligible: fn(HandCard) -> bool,
    ) -> impl Iterator<Item = Uid> + '_ {
        self.player(owner).hand.iter().filter_map(move |p| {
            let candidate = HandCard {
                print: p.id,
                can_install_at_attacked_server: owner == Side::Corp
                    && self.run.as_ref().is_some_and(|run| {
                        self.install_destinations(p)
                            .any(|(site, _)| site == run.server)
                    }),
            };
            eligible(candidate).then_some(p.uid)
        })
    }

    pub(crate) fn card_options(&self, uid: Uid, event: Event, out: &mut Vec<Action>) {
        match self.decision_for(uid, event) {
            Ok(Decision::FromHand {
                eligible, optional, ..
            }) => {
                out.extend(self.hand_options(self.side, eligible).map(Action::Select));
                if optional {
                    out.push(Action::Answer(false));
                }
            }
            Ok(Decision::AssignServer) => {
                let assign = |site| Action::Runner(crate::runner::Choice::Assign(site));
                out.extend(self.servers.iter().map(|s| assign(Some(s.id.clone()))));
                out.push(assign(None));
            }
            Ok(Decision::Choose(choice)) => {
                for yes in [true, false] {
                    if self.can_pay(choice.side, uid, choice.branch(yes)) {
                        out.push(Action::Answer(yes));
                    }
                }
            }
            Ok(Decision::CardType { kinds, .. }) if self.side == Side::Corp => {
                out.extend(kinds.iter().map(|&kind| {
                    Action::CorpChoice(crate::corp_extra::orders::Choice::Type(kind))
                }));
            }
            Ok(Decision::CardType { kinds, .. }) => out.extend(crate::runner::type_choices(kinds)),
            Ok(Decision::Identity { eligible, sort, .. }) => {
                if let Ok(mut choices) = self.identity_options(eligible) {
                    if sort {
                        choices.sort_unstable_by_key(|id| id.name());
                    }
                    out.extend(choices.into_iter().map(Action::Name));
                }
            }
            Ok(Decision::Name {
                hint, historical, ..
            }) => {
                if let Ok(pool) = self.pool_scope() {
                    use trace7_cards::behavior::Naming;
                    let (choices, except) = match hint {
                        Naming::Agenda => (pool.agendas(), None),
                        Naming::ArchivesExceptSource => (
                            pool.current_names(historical),
                            self.piece(uid).map(|p| p.id),
                        ),
                        _ => (pool.nameable(historical), None),
                    };
                    out.extend(
                        choices
                            .iter()
                            .copied()
                            .filter(|id| Some(*id) != except)
                            .map(Action::Name),
                    );
                }
            }
            _ => (),
        }
    }

    fn can_pay(&self, side: Side, uid: Uid, branch: &Branch) -> bool {
        if let Payment::RevealAndTrashRandomHq(count) = branch.payment
            && (side != Side::Corp || self.corp.hand.len() < usize::from(count))
        {
            return false;
        }
        let price = branch.price;
        let player = self.player(side);
        if matches!(branch.payment, Payment::ForfeitSelf)
            && !player.forfeitable_agendas().any(|p| p.uid == uid)
        {
            return false;
        }
        let credits = match side {
            Side::Corp => player.credits,
            Side::Runner => pay::RunnerCharge::branch(uid, branch).funds(self),
        };
        price.affordable(player.clicks.into(), credits.into())
    }

    pub(crate) fn resolve_card(
        &mut self,
        owner: Side,
        source: Uid,
        event: Event,
        answer: Option<(Side, Action)>,
    ) -> Result<()> {
        self.resolve_card_on(owner, source, event, None, answer)
    }

    pub(crate) fn resolve_card_on(
        &mut self,
        owner: Side,
        source: Uid,
        event: Event,
        subject: Option<Uid>,
        answer: Option<(Side, Action)>,
    ) -> Result<()> {
        let (facts, decision) = self.card_instruction_on(
            source,
            event,
            owner,
            answer.as_ref().map(|(side, _)| *side),
            subject,
        )?;
        let effect = Effect::Resolve(event);
        let mut context = Resolution {
            source,
            owner,
            event,
            facts,
            game: self,
            award: None,
        };
        match (decision, answer.map(|(_, action)| action)) {
            (Decision::Done, None) => Ok(()),
            (Decision::FromHand { eligible, .. }, None) => {
                if context.game.hand_options(owner, eligible).next().is_none() {
                    return Ok(());
                }
                context.game.ask(owner, owner, source, effect)
            }
            (Decision::FromHand { optional: true, .. }, Some(Action::Answer(false))) => Ok(()),
            (Decision::FromHand { eligible, then, .. }, Some(Action::Select(uid))) => {
                if !context
                    .game
                    .hand_options(owner, eligible)
                    .any(|candidate| candidate == uid)
                {
                    return Err("Invalid hand selection");
                }
                then(&mut context, uid)
            }
            (Decision::AssignServer | Decision::CardType { .. } | Decision::Name { .. }, None) => {
                context.game.ask(owner, owner, source, effect)
            }
            (
                Decision::CardType { kinds, then, .. },
                Some(Action::Runner(crate::runner::Choice::Type(kind))),
            ) if owner == Side::Runner && kinds.contains(&kind) => then.resolve(&mut context, kind),
            (
                Decision::CardType { kinds, then, .. },
                Some(Action::CorpChoice(crate::corp_extra::orders::Choice::Type(kind))),
            ) if owner == Side::Corp && kinds.contains(&kind) => then.resolve(&mut context, kind),
            (Decision::AssignServer, Some(Action::Runner(crate::runner::Choice::Assign(site)))) => {
                if let Some(site) = site {
                    if context.game.server(&site).is_none() {
                        return Err("No such server");
                    }
                    context
                        .game
                        .record_occurrence(crate::Occurrence::AssignedServer(site.clone()));
                    context
                        .game
                        .runner_state
                        .assignments
                        .push(crate::run::Assignment {
                            source,
                            site,
                            spent: false,
                        });
                }
                Ok(())
            }
            (Decision::Apply(run), None) => run(&mut context),
            (Decision::Ice(rule), None) => rule.apply(&mut context),
            (Decision::Queue(build), None) => {
                let balance = context.count(trace7_cards::behavior::Count::SourceCredits);
                context.queue(&build(balance)?)
            }
            (Decision::Income(rule), None) => rule.apply(&mut context),
            (Decision::Impact(impact), None) => impact.apply(&mut context),
            (Decision::ScaledDamage(damage), None) => damage.apply(&mut context),
            (Decision::Identity { eligible, then, .. }, None) => {
                if context.game.identity_options(eligible)?.is_empty() {
                    then(&mut context, None)
                } else {
                    context.game.ask(owner, owner, source, effect)
                }
            }
            (Decision::Identity { eligible, then, .. }, Some(Action::Name(id))) => {
                if !context.game.identity_options(eligible)?.contains(&id) {
                    return Err("Invalid identity");
                }
                then(&mut context, Some(id))
            }
            (Decision::Name { then, .. }, Some(Action::Name(id))) => {
                context.game.record_reminder(crate::Occurrence::NamedCard {
                    side: owner,
                    print: id,
                });
                then(&mut context, id)
            }
            (Decision::Choose(choice), None) => {
                let side = choice.side;
                if choice.inspects_top_rd() {
                    if side != Side::Corp || context.game.corp.deck.is_empty() {
                        return Err("Invalid R&D focus");
                    }
                    context.game.disclose();
                }
                match (
                    context.game.can_pay(side, source, &choice.yes),
                    context.game.can_pay(side, source, &choice.no),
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
    facts: Context,
    /// The exact score-area movement of this resolving source. A
    /// subsequent reaction can produce other receipts before a win check.
    award: Option<crate::EventRef>,
}

impl Resolution<'_> {
    fn commit(&mut self, side: Side, branch: &Branch) -> Result<()> {
        let price = branch.price;
        if !self.game.can_pay(side, self.source, branch) {
            return Err("Choice is no longer affordable");
        }
        let payment = if price.credits > 0 && price.clicks > 0 {
            self.game.begin_cost_group()
        } else {
            self.game.before_cost()
        };
        match side {
            Side::Corp => self.game.pay(side, price.credits)?,
            Side::Runner => pay::RunnerCharge::branch(self.source, branch).settle(
                self.game,
                self.owner,
                price.credits,
            )?,
        }
        self.game.spend(side, price.clicks)?;
        if let Payment::RevealAndTrashRandomHq(count) = branch.payment {
            self.game.reveal_and_trash_hq(count)?;
        }
        if matches!(branch.payment, Payment::ForfeitSelf) {
            // Bind the accepted instructions while the source is still scored.
            let steps = branch.instructions().ok_or("Missing paid instructions")?;
            payment.defer_effects(self.game, |g| g.effects(self.owner, self.source, steps))?;
            return self.forfeit_self();
        }
        // A callback can mark its activation now. Its queued instructions
        // belong above the caller and below every observer of this payment.
        let instructions = self.game.boundary();
        branch.resolve(self)?;
        if instructions > payment {
            payment.defer_since(self.game, instructions);
        }
        Ok(())
    }

    fn detach(&mut self) -> Result<Piece> {
        let game = &mut self.game;
        if game.accessed_card() == Some(self.source) {
            run::finish_access(game, self.source)?;
        }
        let mut piece = game.detach(self.source)?;
        piece.rezzed = false;
        piece.faceup = true;
        Ok(piece)
    }
}

impl Actions for Resolution<'_> {
    fn change_bad_publicity_counters(
        &mut self,
        delta: i16,
        after: Option<AfterCounters>,
    ) -> Result<()> {
        let source = self
            .game
            .piece_mut(self.source)
            .ok_or("Missing counter source")?;
        let old = source.publicity;
        source.publicity = source
            .publicity
            .checked_add(delta)
            .ok_or("Bad publicity counter limit")?
            .max(0);
        let remaining = source.publicity;
        source.empty.publicity = remaining == 0 && (old > 0 || source.empty.publicity);
        let card = crate::Source::from(&*source);
        let receipt = self.game.record_counter(
            card,
            crate::CounterKind::BadPublicity,
            remaining - old,
            remaining,
        );
        if let Some(after) = after
            && let Some(victory) = after(self, remaining)?
        {
            self.game
                .win_from_award(victory.winner, victory.reason, receipt);
        }
        Ok(())
    }

    fn flip(&mut self) -> Result<u8> {
        let p = self
            .game
            .piece_mut(self.source)
            .ok_or("Missing double-sided card")?;
        if p.id.card().faces.len() != 1 || p.face > 1 {
            return Err("Expected a double-sided card");
        }
        p.face ^= 1;
        let face = p.face;
        if p.id.card().kind == crate::Kind::Identity {
            let identity = crate::Source::from(&*p);
            self.game
                .record_occurrence(crate::Occurrence::IdentityFace { identity, face });
        }
        Ok(face)
    }

    fn context(&self) -> Context {
        self.facts
    }

    fn in_rig(&self) -> bool {
        self.game.rig.iter().any(|p| p.uid == self.source)
    }

    fn in_unprotected_root(&self) -> bool {
        self.game.in_unprotected_root(self.source)
    }

    fn queue(&mut self, effects: &[Effect]) -> Result<()> {
        // Older readers only know how to return an installed program.
        if !crate::resolution::WRITE_FRAMES
            && self.event == Event::Played
            && effects == [Effect::Runner(trace7_cards::RunnerEffect::ReturnSelfToGrip)]
        {
            return self.return_to_hand();
        }
        self.game
            .enqueue(self.owner, self.source, Some(self.event), effects);
        Ok(())
    }

    fn trash_to(&mut self, effects: &[Effect]) -> Result<()> {
        // Queue the benefit below any reactions to the nested cost.
        self.queue(effects)?;
        self.game.trash_as_cost(self.source)
    }

    fn damage(&mut self, amount: usize, kind: Damage) -> Result<()> {
        self.game.damage_from(self.source, amount, kind)
    }

    fn prevented_damage(&mut self, payer: Side, amount: usize, kind: Damage) -> Result<()> {
        let card = self
            .game
            .piece(self.source)
            .ok_or("Missing prevention source")?;
        let receipt = crate::prevention::Receipt {
            card: card.into(),
            kind,
            prevented: amount,
            remaining: 0,
            buyout: Some(payer),
        };
        self.game
            .record_occurrence(crate::Occurrence::DamagePrevented(receipt));
        Ok(())
    }

    fn damage_with_bonus(
        &mut self,
        formula: crate::cards::behavior::DamageFormula,
        kind: Damage,
    ) -> Result<()> {
        self.game.damage_with_bonus(self.source, formula, kind)
    }

    fn damage_and_repeat_on_hit(
        &mut self,
        amount: usize,
        kind: Damage,
        named: crate::PrintId,
    ) -> Result<()> {
        self.game.offer_damage(
            Some(self.source),
            amount,
            kind,
            crate::prevention::After::Repeat {
                event: self.event,
                owner: self.owner,
                named,
            },
        )
    }

    fn offer_revealed_stack(
        &mut self,
        count: u8,
        fee: i16,
        free: fn(trace7_catalog::PrintId) -> bool,
    ) -> Result<()> {
        crate::runner::stack::offer(self.game, self.source, count, fee, free)
    }

    fn create_events(&mut self, print: &str, count: u8) -> Result<()> {
        let id = trace7_catalog::id(print).map_err(|_| "Missing event design")?;
        for _ in 0..count {
            // Creation issues a handle outside the game. Entering the
            // hidden grip issues another, just like every other private move.
            self.game.create_event(id)?;
            let copy = self.game.runner.hand.pop().ok_or("Missing created event")?;
            self.game.give_to_hand(copy, crate::Location::Resolving);
        }
        Ok(())
    }
    fn name_print(&mut self, id: trace7_catalog::PrintId) {
        self.game
            .named_cards
            .retain(|(source, _)| *source != self.source);
        self.game.named_cards.push((self.source, id));
    }

    fn reveal_source(&mut self) -> Result<()> {
        if self.owner == Side::Corp {
            let from = self.game.location_before_move(self.source);
            let p = self.game.piece_mut(self.source).ok_or("Missing source")?;
            if matches!(from, crate::Location::Installed(_)) {
                p.remember_installation();
            }
            let id = p.id;
            // Explicitly revealing a facedown card authorizes its printed
            // name, without turning its physical slot into a public action.
            if !p.rezzed && !p.faceup {
                self.game.start_source(self.source, crate::Cause::PrintOnly);
            }
            self.game.corp_reveal(id, Some(from));
        } else {
            let id = self.game.piece(self.source).ok_or("Missing source")?.id;
            self.game.reveal_one(Side::Runner, id, None);
        }
        Ok(())
    }

    fn announce_type(&mut self, kind: Kind) {
        self.game
            .record_occurrence(crate::Occurrence::NamedType(kind));
    }

    fn reveal_stack_to_grip(&mut self) -> Result<Option<PrintId>> {
        let Some(top) = self.game.runner.deck.first().map(|p| p.uid) else {
            return Ok(None);
        };
        crate::effects::pile::reveal_to_grip(self.game, top).map(Some)
    }

    fn defer_accessed_rd(&mut self) -> bool {
        self.game.bottom_accessed_rd(Some(self.source))
    }

    fn reveal_top(&mut self, side: Side, by: RevealBy) -> Option<(Uid, PrintId)> {
        let card = self.game.player(side).deck.first()?;
        let (uid, id) = (card.uid, card.id);
        self.game
            .reveal_top_cards(side, side, 1, by == RevealBy::Card);
        Some((uid, id))
    }

    fn damage_taken(&self) -> u16 {
        self.game.runner_state.damage_points
    }

    fn trash_top(&mut self, deck: Side, by: Side, count: u16) -> Result<()> {
        let targets: Vec<_> = self
            .game
            .player(deck)
            .deck
            .iter()
            .take(usize::from(count))
            .map(|p| p.uid)
            .collect();
        for target in targets {
            self.game.trash_installed(Some(by), target)?;
        }
        Ok(())
    }

    fn trash(&mut self, uid: Uid) -> Result<()> {
        self.game.trash_by(self.owner, uid)
    }

    fn rehost_inward(&mut self) -> Result<trace7_cards::ice::HostMovement> {
        crate::runner::hosting::advance(self.game, self.source)
    }

    fn queue_on_host(&mut self, effect: fn(Uid) -> Effect) -> Result<bool> {
        let Some(host) = self.game.piece(self.source).and_then(|p| p.host) else {
            return Ok(false);
        };
        self.game.queue_on_installation(self.source, host, effect)?;
        Ok(true)
    }

    fn reveal_central(&mut self) -> Option<trace7_cards::Central> {
        self.game.disclose();
        self.game.secret_server.take()
    }

    fn running_on(&self, central: trace7_cards::Central) -> bool {
        self.game
            .run
            .as_ref()
            .is_some_and(|r| r.server == central.id())
    }

    fn trash_source(&mut self) -> Result<()> {
        self.game.trash_by(self.owner, self.source)
    }

    fn trash_random_grip(&mut self) -> Result<()> {
        self.trash_random_grip_by(self.owner)
    }

    fn trash_random_grip_by(&mut self, by: Side) -> Result<()> {
        let count = self.game.runner.hand.len();
        if count == 0 {
            return Err("Empty grip");
        }
        let index = self.game.random(count);
        self.game.trash_by(by, self.game.runner.hand[index].uid)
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
        game.trash_corp_group(self.owner, targets, false)
    }

    fn unpreventable_tag(&mut self, count: u8) -> Result<()> {
        self.game.unpreventable_tag(count)
    }

    fn tag(&mut self, count: u16) -> Result<()> {
        self.game.tag(count)
    }

    fn remove_all_tags(&mut self) -> Result<()> {
        self.game.remove_tags_by(self.owner, self.game.runner.tags)
    }

    fn spend_advancement(&mut self, count: u8) -> Result<()> {
        self.game.spend_advancement(self.source, count)
    }

    fn clear_advancements(&mut self) -> Result<()> {
        let count = self
            .game
            .piece(self.source)
            .ok_or("Missing advancement source")?
            .advancement;
        if count > 0 {
            self.game.remove_advancements(self.source, count)?;
        }
        Ok(())
    }

    fn gain_clicks(&mut self, side: Side, count: u8) -> Result<()> {
        self.game.gain_clicks(side, count)
    }

    fn lose_clicks(&mut self, side: Side, count: u8) -> Result<()> {
        self.game.lose_clicks(side, count)
    }

    fn other_scored_copy(&self) -> bool {
        self.game
            .piece(self.source)
            .is_some_and(|source| self.game.other_scored_copy(source))
    }

    fn count(&self, what: trace7_cards::behavior::Count) -> i16 {
        use trace7_cards::behavior::Count::*;
        let game = &self.game;
        let copies = |cards: &[Piece]| {
            game.piece(self.source).map_or(0, |source| {
                cards.iter().filter(|p| p.id == source.id).count()
            })
        };
        let n =
            match what {
                ClicksLostThisRun => game
                    .run
                    .as_ref()
                    .map_or(0, |run| usize::from(run.click_lost)),
                ClickGainsDuringRuns => usize::from(game.run_click_gains()),
                EncounteredRezCost => {
                    return game
                        .run
                        .as_ref()
                        .and_then(|run| run.ice)
                        .and_then(|uid| game.piece(uid))
                        .and_then(|ice| game.modified_ice_rez_cost(ice))
                        .unwrap_or(0);
                }
                SourcePower => return game.piece(self.source).map_or(0, |p| p.power),
                SourceCredits => return game.piece(self.source).map_or(0, |p| p.credits),
                Hq => game.corp.hand.len(),
                FaceupArchiveTypes | FaceupAgendas => {
                    let (types, agendas) = trace7_cards::economy::archive_counts(
                        game.corp.discard.iter().filter(|p| p.faceup).map(|p| p.id),
                    );
                    if matches!(what, FaceupAgendas) {
                        agendas
                    } else {
                        types
                    }
                }
                RunnerAgendas => game.runner.scored.len(),
                SuccessfulRuns => game.successful.len(),
                ScoredCopies(side) => copies(&game.player(side).scored),
                DistinctScoredTitles(side) => trace7_cards::economy::distinct_titles(
                    game.player(side).scored.iter().map(|p| p.id),
                ),
                ProtectedRemotes => game
                    .servers
                    .iter()
                    .filter(|s| !run::central(&s.id) && !s.ice.is_empty() && !s.root.is_empty())
                    .count(),
                RootedRemotes => game
                    .servers
                    .iter()
                    .filter(|s| !run::central(&s.id) && !s.root.is_empty())
                    .count(),
                AdvancedCards => game.installed().filter(|p| p.advancement > 0).count(),
                ProtectsCentral => usize::from(game.servers.iter().any(|s| {
                    crate::run::central(&s.id) && s.ice.iter().any(|p| p.uid == self.source)
                })),
                InstalledResourceSubtype(subtype) => game
                    .rig
                    .iter()
                    .filter(|p| {
                        p.faceup
                            && p.id.card().kind == crate::Kind::Resource
                            && p.id.card().has_subtype(subtype)
                    })
                    .count(),
                InstalledRunnerKind(kind) => {
                    crate::corp_extra::installed_runner_kind(game, kind).count()
                }
                InstalledRunnerSubtype(subtype) => game
                    .rig
                    .iter()
                    .filter(|p| p.faceup && p.id.card().has_subtype(subtype))
                    .count(),
                RezzedAssetsHere => game
                    .servers
                    .iter()
                    .find(|s| s.root.iter().any(|p| p.uid == self.source))
                    .map_or(0, |s| {
                        s.root
                            .iter()
                            .filter(|p| p.rezzed && p.id.card().kind == crate::Kind::Asset)
                            .count()
                    }),
                EncounterRows => game.run.as_ref().map_or(0, |run| run.subs.len()),
                PrintedX => {
                    use trace7_cards::ice::Strength;
                    return game.piece(self.source).map_or(0, |card| {
                        crate::run::IceContext::new(game, card).printed_x()
                    });
                }
                ProtectingIce => game
                    .servers
                    .iter()
                    .find(|s| s.root.iter().chain(&s.ice).any(|p| p.uid == self.source))
                    .map_or(0, |s| s.ice.len()),
                RezzedIce | RezzedIceOf(_) => game
                    .servers
                    .iter()
                    .flat_map(|s| &s.ice)
                    .filter(|p| {
                        p.rezzed
                            && match what {
                                RezzedIceOf(subtype) => game.ice_has_type(p, subtype),
                                _ => true,
                            }
                    })
                    .count(),
                RezzedSubtype(subtype) => game
                    .installed()
                    .filter(|p| p.rezzed && game.corp_has_type(p, subtype))
                    .count(),
                RunnerCards(cards) => cards.count(
                    game.piece(self.source).map(|p| p.id),
                    game.runner.discard.iter().map(|p| p.id),
                    game.rig.iter().filter(|p| p.faceup).map(|p| p.id),
                ),
                GripLimit => game.hand_limit(Side::Runner),
                RunnerClicks => return i16::from(game.runner.clicks),
                UnusedMemory => {
                    return (crate::runner::unused_memory(game)).max(0);
                }
            };
        n as i16
    }

    fn gain(&mut self, side: Side, amount: i16) -> Result<()> {
        self.game.card_gain(self.source, side, amount)
    }

    fn change_next_clicks(&mut self, delta: i16) -> Result<()> {
        self.game.change_next_clicks(delta)
    }

    fn lose_clicks_at_start(&mut self, side: Side, count: u8) -> Result<()> {
        let due = &mut self.game.player_mut(side).start_loss;
        *due = due.saturating_add(count);
        Ok(())
    }

    fn prevent_scoring_this_turn(&mut self) {
        self.game.block_scoring(self.source, None);
    }

    fn prevent_advance_this_turn(&mut self) {
        self.game.advance_blocked = true;
    }

    fn skip_discard_this_turn(&mut self) {
        self.game.skip_discard = true;
    }

    fn block_attacked_server(&mut self) -> Result<bool> {
        let run = self.game.run.as_ref().ok_or("Missing run")?;
        self.game
            .runner_state
            .blocked_servers
            .push(run.server.clone());
        Ok(run.successful)
    }

    fn shuffle_source_into_deck(&mut self) -> Result<()> {
        let from = self.game.location_before_move(self.source);
        let card = self.detach()?;
        let source = crate::Source::from(&card);
        let owner = card.id.card().side;
        if let Some(card) = self.game.deck_entry(card, from) {
            self.game.return_for_shuffle(card);
        }
        self.game.with_print_source(source, |g| g.shuffle(owner));
        Ok(())
    }

    fn shuffle_hq_into_rd(&mut self) {
        self.game.shuffle_hand_back(Side::Corp);
    }

    fn trash_runner_cards(&mut self, grip: bool, installed: fn(PrintId) -> bool) -> Result<()> {
        crate::runner::protect::Batch::select(self.game, self.owner, grip, installed)
            .offer(self.game)
    }

    fn trash_runner_type(&mut self, kind: crate::Kind, subtypes: &[&str]) -> Result<()> {
        let targets: Vec<_> = self
            .game
            .rig
            .iter()
            .filter(|p| {
                p.faceup
                    && p.id.card().kind == kind
                    && (subtypes.is_empty() || subtypes.iter().any(|s| p.id.card().has_subtype(s)))
            })
            .map(|p| p.uid)
            .collect();
        for uid in targets {
            self.game.trash_by(Side::Corp, uid)?;
        }
        Ok(())
    }

    fn forfeit_self(&mut self) -> Result<()> {
        self.game.forfeit(self.source)
    }

    fn mark_scored_this_turn(&mut self, pending: bool) -> Result<()> {
        let serial = self.game.serial;
        self.game
            .piece_mut(self.source)
            .ok_or("Missing scored agenda")?
            .scored_turn = pending.then_some(serial);
        Ok(())
    }

    fn shuffle_self_into_rd(&mut self) -> Result<()> {
        let g = &mut self.game;
        let mut card = if let Some(side) = g.score_owner(self.source) {
            g.take_scored(side, self.source)?
        } else if g.copied_agenda().is_some_and(|p| p.uid == self.source) {
            g.detach(self.source)?
        } else {
            return Err("Missing shuffle source");
        };
        card.faceup = false;
        g.rotate(&mut card);
        g.corp.deck.insert(0, card);
        g.shuffle(Side::Corp);
        Ok(())
    }

    fn scored_victory(
        &mut self,
        side: Side,
        count: usize,
        matches: fn(trace7_catalog::PrintId) -> bool,
        reason: &'static str,
    ) {
        if self
            .game
            .player(side)
            .scored
            .iter()
            .filter(|p| matches(p.id))
            .count()
            >= count
        {
            self.game.win_from_award(side, reason, self.award);
        }
    }

    fn add_to_score(&mut self, side: Side, points: i16) -> Result<()> {
        let from = self.game.location_before_move(self.source);
        let mut piece = self.detach()?;
        // Adding a card directly does not count as scoring or stealing.
        piece.score_value = Some(points);
        self.award = self.game.add_score_from(piece, side, Some(from))?;
        Ok(())
    }

    fn load_agenda_counters(&mut self, side: Side, amount: i16) -> Result<()> {
        self.game.load_agenda_counters(self.source, side, amount)
    }

    fn add_agenda_counters(&mut self, side: Side, count: i16) -> Result<()> {
        if count < 0 {
            return Err("Invalid agenda counters");
        }
        self.game.change_agenda_counters(self.source, side, count)
    }

    fn set_excess_counters(&mut self) -> Result<()> {
        let piece = self
            .game
            .piece(self.source)
            .ok_or("Missing scored agenda")?;
        let amount = piece
            .excess_counters()
            .ok_or("Invalid excess advancement counters")?;
        self.game
            .change_agenda_counters(self.source, crate::Side::Corp, amount - piece.agenda)
    }

    fn add_counters_to_agendas(&mut self, side: Side, count: u8) -> Result<()> {
        // Scored non-agendas contribute points but do not receive counters.
        let agendas: Vec<_> = self
            .game
            .player(side)
            .scored
            .iter()
            .filter(|p| p.id.card().kind == crate::Kind::Agenda)
            .map(|p| p.uid)
            .collect();
        for uid in agendas {
            self.game.change_agenda_counters(uid, side, count.into())?;
        }
        Ok(())
    }

    fn spend_agenda_counters(&mut self, count: u8) -> Result<()> {
        self.game.spend_agenda(self.source, count)
    }

    fn remove_agenda_counters(&mut self, side: Side, count: i16) -> Result<()> {
        if count < 0 {
            return Err("Invalid agenda counters");
        }
        self.game.change_agenda_counters(self.source, side, -count)
    }

    fn remove_from_heap(&mut self, named: Option<trace7_catalog::PrintId>) {
        if self.game.heap_locked() {
            return;
        }
        let runner = &mut self.game.runner;
        if let Some(id) = named {
            runner
                .removed
                .extend(runner.discard.extract_if(.., |p| p.id == id));
        } else {
            runner.removed.append(&mut runner.discard);
        }
    }

    fn runner_look(&mut self, owner: Side) -> Option<(Uid, trace7_catalog::PrintId)> {
        let top = self.game.player(owner).deck.first()?;
        let (uid, print) = (top.uid, top.id);
        self.game.look_at_top(Side::Runner, owner, 1, false);
        Some((uid, print))
    }
    fn shuffle_and_top(&mut self, side: Side) -> Option<trace7_catalog::PrintId> {
        self.game.shuffle(side);
        self.game.player(side).deck.first().map(|p| p.id)
    }

    fn lose_credits(&mut self, side: Side, amount: i16) -> i16 {
        if self.owner == Side::Corp && side == Side::Runner {
            self.game.lose_to_corp(amount)
        } else {
            self.game.lose_credits(side, amount)
        }
    }

    fn credit_transfer(&mut self, terms: trace7_cards::economy::Transfer) -> Result<()> {
        self.game
            .credit_transfer(self.owner, self.source, Some(self.event), terms)
    }

    fn claim_first_advance(&mut self) -> bool {
        let serial = self.game.serial;
        self.game
            .piece_mut(self.source)
            .is_some_and(|p| p.first_advanced.replace(serial) != Some(serial))
    }

    fn protect_title(&mut self) -> Result<()> {
        if self.game.accessed_card() != Some(self.source) || self.facts.title_protected_before {
            return Err("Unavailable agenda protection");
        }
        let id = self.game.piece(self.source).ok_or("Missing agenda")?.id;
        self.game.protect_title_this_turn(id);
        Ok(())
    }

    fn jack_out(&mut self) -> Result<()> {
        crate::run::jack_out(self.game)
    }

    fn advance_source(&mut self, count: i16) -> Result<()> {
        if self.game.installed().any(|p| p.uid == self.source) {
            self.game.place_advancement(self.source, count)?;
        }
        Ok(())
    }

    fn approached_ice(&self) -> bool {
        self.game.run.as_ref().is_some_and(|r| r.approached_ice)
    }

    fn install_on_attacked_server(&mut self, uid: Uid, depth: usize) -> Result<()> {
        let server = self
            .game
            .run
            .as_ref()
            .ok_or("Missing attacked server")?
            .server
            .clone();
        self.game.install_inward(uid, &server, depth)
    }

    fn mark_used(&mut self) -> Result<()> {
        let serial = self.game.serial;
        self.game
            .piece_mut(self.source)
            .ok_or("Missing source")?
            .used = Some(serial);
        Ok(())
    }
    fn take_local_virus(&mut self) -> bool {
        self.game
            .rig
            .iter()
            .any(|p| p.uid == self.source && p.virus > 0)
            && self.game.change_virus(self.source, -1).is_ok()
    }

    fn change_virus(&mut self, amount: i16) -> Result<()> {
        if amount < 0 {
            let count = u8::try_from(amount.unsigned_abs()).map_err(|_| "Too many counters")?;
            return crate::runner::virus::spend(
                self.game,
                self.source,
                count,
                crate::runner::virus::Then::Done,
            );
        }
        self.game.change_virus(self.source, amount)
    }

    fn grant_approached_row(&mut self) -> Result<()> {
        let target =
            crate::corp_extra::selection::approached(self.game).ok_or("No approached ice")?;
        run::grant_from(self.game, self.source, target, 1)
    }

    fn grant_self_rows(&mut self, count: usize) -> Result<()> {
        if count == 0 || self.game.run.as_ref().is_none_or(|r| r.off_run()) {
            return Ok(());
        }
        run::grant_from(self.game, self.source, self.source, count)
    }

    fn add_run_strength(&mut self, amount: i16) -> Result<()> {
        let run = self.game.run.as_mut().ok_or("Missing run")?;
        run.active.history.strengthen(self.source, amount)
    }
    fn remember_encountered_ice(&mut self) -> Result<()> {
        let run = self.game.run.as_mut().ok_or("Missing run")?;
        if let Some(ice) = run.ice {
            run.active.history.remember(self.source, ice);
        }
        Ok(())
    }
    fn encountered_strength(&self) -> Option<i16> {
        let uid = self.game.run.as_ref()?.ice?;
        run::strength(self.game, uid)
    }
    fn trash_encountered_ice(&mut self) -> Result<()> {
        self.game.trash_encountered_ice()
    }
    fn return_encountered_ice(&mut self) -> Result<()> {
        let run = self.game.run.as_ref().ok_or("Missing run")?;
        if let Some(ice) = run.ice
            && self.game.installed().any(|p| p.uid == ice)
        {
            self.game.return_to_hand(ice)?;
        }
        Ok(())
    }
    fn prevent_run_end(&mut self) -> Result<()> {
        crate::prevention::interrupt::prevent_stop(self.game, self.source)
    }

    fn skip_next_subroutines(&mut self, count: u8) -> Result<()> {
        self.game
            .run
            .as_mut()
            .ok_or("Missing run")?
            .active
            .history
            .skip_next = count;
        Ok(())
    }

    fn return_to_hand(&mut self) -> Result<()> {
        let from = self.game.location_before_move(self.source);
        if matches!(from, crate::Location::Installed(_)) {
            let p = self
                .game
                .piece(self.source)
                .ok_or("Missing installed card")?;
            let source = crate::Source::from(p);
            let public = p.rezzed || p.faceup;
            let card = self.detach()?;
            self.game.returned_card(card, source, from, public, true);
        } else {
            let card = self.detach()?;
            self.game.give_to_hand(card, from);
        }
        Ok(())
    }

    fn change_ice_strength(&mut self, delta: i16) -> Result<()> {
        let uid = self
            .game
            .run
            .as_ref()
            .ok_or("No run in progress")?
            .ice
            .ok_or("No encountered ice")?;
        let target = self.game.piece(uid).map(crate::Source::from);
        let public = self
            .game
            .piece(self.source)
            .filter(|p| p.faceup || p.rezzed)
            .map(crate::Source::from);
        let origin = self
            .game
            .queue
            .origin()
            .filter(|o| public.is_some() && o.cause.source() == public);
        let run = self.game.run.as_mut().ok_or("No run in progress")?;
        run.strengthen(uid, delta);
        if let (Some(target), Some(origin)) = (target, origin) {
            run.lasting_strength.push((target, origin, delta));
        }
        Ok(())
    }

    fn switch_identity(&mut self, id: PrintId) -> Result<()> {
        let g = &mut self.game;
        let next = g.create_copy(id)?;
        // Ongoing damage protection, click losses and tag shields belong
        // to the player. Only counters and uses on the old copy expire.
        g.runner.identity = next;
        g.record_occurrence(crate::Occurrence::IdentityChanged(crate::Source::from(
            &g.runner.identity,
        )));
        Ok(())
    }

    fn remove_from_game(&mut self, reason: crate::cards::Removal) -> Result<()> {
        // An earlier reaction can uninstall this very copy and replace
        // its destination with removal. Its queued cleanup is then done.
        if reason == crate::cards::Removal::Cleanup
            && self
                .game
                .player(self.owner)
                .removed
                .iter()
                .any(|p| p.uid == self.source && p.faceup)
        {
            return Ok(());
        }
        self.game.remove_with_reason(self.source, reason)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        Occurrence,
        Side::{Corp, Runner},
        test_support::{install, restore, table},
    };
    use trace7_cards::behavior::Victory;

    #[test]
    fn networking_cannot_absorb_damage_triggered_by_its_own_buyback() {
        for lethal in [false, true] {
            let mut g = table();
            install(&mut g, "dadiana_chacon");
            install(&mut g, "titanium_ribs");
            if lethal {
                g.runner.hand.truncate(3);
            }
            let event = &mut g.runner.hand[0];
            event.id = crate::id("networking").unwrap();
            let uid = event.uid;
            g.runner.tags = 2;
            g.runner.credits = 1;
            g.apply(Action::Play { uid, cost: 0 }).unwrap();
            assert_eq!((g.runner.tags, g.runner.credits), (1, 1));
            let mut declined = restore(&g);
            declined.apply(Action::Answer(false)).unwrap();
            assert_eq!((declined.runner.tags, declined.runner.credits), (1, 1));
            assert!(declined.runner.discard.iter().any(|p| p.uid == uid));
            assert!(declined.winner.is_none());
            g.apply(Action::Answer(true)).unwrap();
            assert_eq!((g.runner.tags, g.runner.credits), (1, 0));
            assert!(!g.runner.hand.iter().any(|p| p.uid == uid));
            if lethal {
                assert_eq!(g.winner, Some(Corp));
                assert_eq!(g.reason.as_deref(), Some("flatline"));
                continue;
            }
            assert!(g.runner.resolving.iter().any(|p| p.uid == uid));
            assert!(g.has_resolution_frames());
            assert!(!g.actions().contains(&Action::Select(uid)));
            let losses: Vec<_> = g.runner.hand.iter().take(3).map(|p| p.uid).collect();
            for mut branch in [restore(&g), g] {
                for &card in &losses {
                    branch.apply(Action::Select(card)).unwrap();
                }
                assert_eq!(branch.runner.hand.len(), 2);
                assert!(branch.runner.hand.iter().any(|p| p.uid == uid));
                assert!(branch.runner.resolving.is_empty());
                assert_eq!((branch.runner.tags, branch.runner.credits), (1, 0));
            }
        }
    }

    #[test]
    fn the_paid_anansi_draw_waits_for_the_runners_funding_reaction() {
        use crate::runner::{Choice::Mode, Mode::Load};
        let mut g = table();
        let ice = install(&mut g, "anansi");
        let bank = install(&mut g, "net_mercur");
        g.piece_mut(bank).unwrap().credits = 1;
        g.runner.credits = 1;
        g.apply(Action::Run("hq".into())).unwrap();
        // Exercise this printed instruction independently of the preceding
        // optional Corp draw on the same subroutine.
        g.resolve_card(Corp, ice, Event::Subroutine, None).unwrap();
        let hand = g.runner.hand.len();
        let top = g.runner.deck[0].uid;
        g.apply(Action::Answer(true)).unwrap();
        assert_eq!((g.runner.credits, g.piece(bank).unwrap().credits), (0, 0));
        assert_eq!(g.runner.hand.len(), hand);
        assert_eq!(g.runner.deck[0].uid, top);
        for mut branch in [restore(&g), g] {
            branch.apply(Action::Runner(Mode(Load))).unwrap();
            assert_eq!(branch.runner.hand.len(), hand + 1);
            assert!(branch.runner.hand.iter().any(|p| p.uid == top));
            assert_eq!(branch.piece(bank).unwrap().credits, 1);
            assert_eq!(branch.runner.credits, 0);
        }
    }

    #[test]
    fn paid_turn_start_programs_grant_counters_and_clicks_after_the_cost() {
        for (print, price) in [("darwin", 1), ("reboot_darwin", 1), ("algernon", 2)] {
            let mut g = table();
            install(&mut g, "dadiana_chacon");
            install(&mut g, "titanium_ribs");
            let source = install(&mut g, print);
            g.runner.credits = price;
            g.resolve_card(Runner, source, Event::TurnStarted, None)
                .unwrap();
            g.apply(Action::Answer(true)).unwrap();
            assert_eq!((g.runner.credits, g.runner.clicks), (0, 4));
            assert_eq!(g.piece(source).unwrap().virus, 0);
            let algernon = print == "algernon";
            assert_eq!(g.piece(source).unwrap().used == Some(g.serial), algernon);
            for mut branch in [restore(&g), g] {
                let losses: Vec<_> = branch.runner.hand.iter().take(3).map(|p| p.uid).collect();
                for card in losses {
                    branch.apply(Action::Select(card)).unwrap();
                }
                assert_eq!(branch.runner.credits, 0);
                assert_eq!(branch.runner.clicks, if algernon { 5 } else { 4 });
                assert_eq!(
                    branch.piece(source).unwrap().virus,
                    if algernon { 0 } else { 1 }
                );
            }
        }
    }

    #[test]
    fn counter_victory_stays_bound_to_the_debit_after_an_unrelated_gain() {
        let mut game = table();
        let source = install(&mut game, "superdeep_borehole");
        game.piece_mut(source).unwrap().publicity = 1;
        game.begin_recording();
        game.start_card(source);
        let event = Event::TurnStarted;
        let facts = game.card_context(game.piece(source).unwrap(), event);
        let mut action = Resolution {
            game: &mut game,
            source,
            owner: Corp,
            event,
            facts,
            award: None,
        };
        action
            .change_bad_publicity_counters(
                -1,
                Some(|g, remaining| {
                    // Both receipts have the same source and invocation.
                    g.gain(Corp, 1)?;
                    Ok((remaining == 0).then_some(Victory {
                        winner: Corp,
                        reason: "counter",
                    }))
                }),
            )
            .unwrap();
        let [counter, credit] = game.activity().events.as_slice() else {
            panic!("expected a counter debit followed by income");
        };
        assert!(matches!(
            counter.fact,
            Occurrence::Counter { delta: -1, .. }
        ));
        assert!(matches!(credit.fact, Occurrence::Credits(_)));
        assert_eq!(credit.origin, counter.origin);
        assert_eq!(game.outcome.as_ref().unwrap().receipt, Some(counter.id));
    }
}
