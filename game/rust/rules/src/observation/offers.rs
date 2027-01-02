//! Policy terms for individual legal moves. Do not copy an action verbatim
//! into the observation: targets can be hidden, particularly in Archives.
mod choices;
mod encounter;
mod picks;
mod rez;
use super::*;
use crate::{
    Effect, Phase, Piece, Uid, definition, run, runner,
    visibility::{Board, Zone},
};

impl Offer {
    fn mode(&mut self, id: &str) {
        self.mode = Some(id.into());
    }

    fn target(&mut self, board: &Board<'_>, uid: Uid) {
        let Some(p) = board.g.piece(uid) else { return };
        // Opposing central cards have no persistent handles. Only a
        // previously seen HQ card or the actual access can acquire an
        // observation-local alias when the whole menu is projected.
        if p.id.card().side != board.seat {
            let owner = board.g.player(p.id.card().side);
            let hand = owner.hand.iter().any(|q| q.uid == uid);
            if (hand || owner.deck.iter().any(|q| q.uid == uid))
                && !(board.seat == Side::Runner
                    && (hand && board.hand_visible(Side::Corp)(p)
                        || run::viewed_access(board.g, board.seat).is_some_and(|q| q.uid == uid)))
            {
                return;
            }
        }
        self.card = Some(board.g.handle(p));
        if board.visible(p, Zone::Hand) {
            self.id = Some(p.id);
        }
    }

    fn subroutine(&mut self, board: &Board<'_>, pick: run::RowChoice) {
        use RowAction::*;
        let operation = pick.operation.public();
        self.sub_operation = Some(operation);
        match operation {
            Keep | KeepPaid => return, // A breaker exception, not a row to break.
            Order => {
                self.amount = Some(pick.index as i64);
                // Never feed a ranking into the AI's break target selector.
                return;
            }
            Fire | Copy => self.pick_purpose = Some(PickPurpose::FireSub),
            Break => {}
        }
        self.amount = Some(pick.index as i64);
        if let Some(row) = board.observed_row(pick.ice, pick.index) {
            self.sub_index = Some(pick.index);
            self.row = row;
        }
    }

    fn pick(&mut self, b: &Board<'_>, uid: Uid, purpose: Option<PickPurpose>) {
        self.kind = OfferKind::Select;
        self.card_pick = true;
        self.pick_purpose = purpose;
        self.target(b, uid);
    }

    fn ability_terms(&mut self, ability: &trace7_cards::Ability) {
        if let Some(mode) = ability.mode {
            self.ability_mode = mode.id;
            self.ability_order = mode.order;
        }
        if matches!(
            ability.encounter(),
            Some(trace7_cards::ability::Encounter::DerezAfterFullBreak)
        ) {
            self.interaction = Some(Interaction::Derez { effective: true });
        }
    }

    fn direct_terms(
        &mut self,
        g: &crate::Game,
        p: &Piece,
        index: usize,
    ) -> Option<crate::terms::PrintedAbility> {
        let text = g.printed_ability(p, index)?;
        let ability = text.ability;
        if self.id == Some(p.id) {
            if p.id == text.print {
                self.ability_id = Some(ability.id);
            } else {
                self.copied_ability = Some((text.print, ability.id));
            }
        }
        self.ability_terms(ability);
        Some(text)
    }

    fn ability(&mut self, b: &Board<'_>, p: &Piece, index: usize) {
        self.target(b, p.uid);
        let Some(text) = self.direct_terms(b.g, p, index) else {
            return;
        };
        let ability = text.ability;
        if !b.seat.is_corp()
            && let Some(install) = text.definition.heap_install
            && ability.effects().contains(&Effect::Runner(
                trace7_cards::RunnerEffect::InstallProgramFromHeap,
            ))
        {
            let g = b.g;
            self.interaction = Some(Interaction::Recover {
                trade: ability.requirement
                    == Some(trace7_cards::ability::Requirement::ProgramTrade)
                    && !g.trashed_program(),
                programs: g
                    .runner
                    .discard
                    .iter()
                    .filter(|p| (install.accepts)(p.id))
                    .filter_map(|p| {
                        let credits = runner::recovery_quote(g, p, install.discount)?;
                        let hosts = if definition(p.id)?
                            .modifiers
                            .contains(&trace7_cards::Modifier::HostIce)
                        {
                            g.ice_hosts_for(p.id).map(|ice| g.handle(ice)).collect()
                        } else {
                            Vec::new()
                        };
                        Some(Recovery {
                            card: g.handle(p),
                            credits: credits.into(),
                            memory: runner::memory_cost(g, p).into(),
                            hosts,
                        })
                    })
                    .collect(),
            });
        }
        if ability
            .effects()
            .contains(&Effect::Runner(trace7_cards::RunnerEffect::MoveHost))
        {
            self.interaction = Some(Interaction::MoveHost {
                program: p.id,
                targets: runner::hosting::targets(b.g, p.uid)
                    .map(|ice| b.g.handle(ice))
                    .collect(),
            });
        }
        self.play_warning = b.g.ability_warning(p, ability).is_some();
    }
}

impl Game {
    /// Classify an actual command in its parent position, even if no menu
    /// exists (playback). Never re-price or regenerate historical offers.
    pub fn action_kind(&self, action: &Action) -> &'static str {
        let mut offer = Offer::default();
        Board {
            g: self,
            seat: self.side,
        }
        .identify(action, &mut offer);
        offer.kind.key()
    }
}

impl Board<'_> {
    /// Shared actor-facing command identity. A card picked from an anonymous
    /// search can be a choice, while the same print on the table is a select.
    /// Use the very same selector and visibility checks as the acting seat.
    fn identify(&self, a: &Action, o: &mut Offer) {
        use Action::*;
        let g = self.g;
        o.kind = OfferKind::Choice;
        o.kind = match a {
            Keep => OfferKind::Keep,
            Mulligan => OfferKind::Mulligan,
            Continue => OfferKind::Continue,
            EndTurn => OfferKind::EndTurn,
            Credit => OfferKind::Credit,
            Draw => OfferKind::Draw,
            Discard(_) => OfferKind::Select,
            Play { .. } => OfferKind::Play,
            Install { uid, server, .. } => {
                let Some(p) = g.piece(*uid) else { return };
                if server.is_some()
                    && (g.phase == Phase::Run
                        && g.run.as_ref().is_some_and(|r| r.installing == Some(p.uid))
                        || g.install_destination(p).is_some())
                {
                    o.pick_purpose = Some(PickPurpose::Install);
                    OfferKind::Choice
                } else {
                    OfferKind::Play
                }
            }
            Rez { .. } => OfferKind::Rez,
            Advance(_) => OfferKind::Advance,
            Score(_) => OfferKind::Score,
            Trash { .. } => OfferKind::TrashResource,
            Ability { uid, index } => {
                let Some(p) = g.piece(*uid) else { return };
                if g.printed_ability(p, *index)
                    .is_some_and(|text| text.ability.is_expend())
                {
                    OfferKind::Expend
                } else {
                    OfferKind::Ability
                }
            }
            Run(_) => OfferKind::Run,
            RemoveTag => OfferKind::RemoveTag,
            Purge => OfferKind::Purge,
            Select(uid) => return o.select(self, *uid),
            CorpChoice(c) => return o.corp(self, c),
            Runner(c) => return o.runner(self, c),
            Encounter(c) => {
                use run::Choice::*;
                match c {
                    FullBreak { .. } => OfferKind::DynamicAbility,
                    ClickBreak(_) | GripBreak | CreditBreak(_) => OfferKind::RunnerAbility,
                    Pump { .. }
                    | KeepSub { .. }
                    | Granted { .. }
                    | Break { .. }
                    | PerRow { .. }
                    | Alternate { .. }
                    | Interface(_)
                    | HostAccess { .. } => OfferKind::Ability,
                    JackOut => OfferKind::JackOut,
                    InstallIce(_) => OfferKind::Select,
                    _ => OfferKind::Choice,
                }
            }
            Bid(_) | Deposit(_) | Name(_) | Answer(_) | Both(_) | Funding(_) | Prevent(_)
            | RaidPayout(_) => OfferKind::Choice,
        };
    }

    pub(super) fn observed_offer(&self, a: &Action) -> Offer {
        use Action::*;
        let g = self.g;
        let terms = g.action_terms(a);
        // A reply authorizes its instruction's fixed charge. Keep quotes
        // for proposed installs and activated abilities on their own edges.
        let (credits, clicks) = if matches!(
            a,
            Answer(_)
                | CorpChoice(_)
                | Select(_)
                | Prevent(_)
                | Deposit(_)
                | Both(_)
                | Runner(_)
                | Encounter(run::Choice::Spend(_) | run::Choice::Pay(_))
        ) {
            g.selection_from(a, &terms)
        } else {
            (terms.credits, terms.clicks)
        };
        let fixed = g.fixed_install(a);
        let servers = g.offered_servers(a);
        let lacks_target = servers.as_ref().is_some_and(Vec::is_empty);
        let mut result = Offer {
            breach: terms.breach,
            contest: g.bid(a).map(|bid| bid.contest),
            prior_actions: if self.seat.is_corp()
                && g.active == self.seat
                && g.phase == crate::Phase::Action
            {
                g.prior_actions(a)
            } else {
                0
            },
            trigger: g.order_binding(a).is_some(),
            trash_from_hq: terms.trash_from_hq().unwrap_or_default(),
            dynamic_ability: terms.dynamic_ability,
            boost_duration: terms.boost_duration,
            early_answer: terms.early_answer,
            secondary: terms.priority != crate::terms::Priority::Ordinary,
            click_cost: clicks.unwrap_or_default().into(),
            credit_cost: fixed
                .map(|(_, _, fee)| fee)
                .or(credits)
                .unwrap_or_default()
                .into(),
            full_break_strength: terms.full_break.as_ref().map_or(0, |q| {
                match (q.activation(), q.pump) {
                    (Action::Encounter(run::Choice::Pump { amount, .. }), Some((times, ..))) => {
                        i64::from(*amount) * i64::from(times)
                    }
                    _ => 0,
                }
            }),
            counters_spent: terms.full_break.as_ref().map_or(0, |q| {
                [q.cost.break_counter, q.cost.counter_boost]
                    .into_iter()
                    .flatten()
                    .map(|(_, n)| n as i64)
                    .sum()
            }),
            break_quote: terms
                .breaks
                .or_else(|| g.manual_break_floor(a))
                .and_then(|q| {
                    Some(Box::new(crate::observation::ObservedBreak {
                        source: (),
                        full: q.full,
                        counter_pump: q.counter_pump,
                        ice: g.uid(q.ice?),
                        rate: q.rate,
                        max: q.max,
                        rows: q.rows.into_iter().map(|id| g.row_handle(id)).collect(),
                        eligible: q.eligible,
                        printed: q.printed,
                        limit: q.limit,
                        pump: q.pump,
                    }))
                }),
            run_targets: servers
                .unwrap_or_default()
                .into_iter()
                .map(String::from)
                .collect(),
            ..Offer::default()
        };
        let o = &mut result;
        self.identify(a, o);
        if let Some(pick) = g.row_choice(a) {
            o.subroutine(self, pick);
        }
        // The actor may decline the current Archives question with a No
        // that also covers other copies. Keep both facts for the policy.
        if let Some((uid, scope)) = g.decline_scope(a) {
            o.mode(scope.mode());
            o.answer = matches!(a, Answer(false)).then_some(false);
            o.alternative = Some(Box::new(Alternative::DeclineCopies {
                scope,
                source: g.public_piece(uid).map(|p| g.handle(p)),
            }));
            return result;
        }
        match a {
            Keep | Mulligan | Continue | EndTurn | Credit | Draw | RemoveTag | Select(_)
            | CorpChoice(_) | Runner(_) => {}
            Discard(uid) => o.pick(self, *uid, g.selection_purpose(a)),
            Play { uid, .. } => {
                o.target(self, *uid);
                if let Some(p) = g.piece(*uid)
                    && let Some(d) = definition(p.id)
                {
                    if self.seat.is_corp() {
                        o.denied_runner_clicks = d
                            .runner_start_loss(crate::Event::Played)
                            .map(|n| g.denied_runner_clicks(n));
                    }
                    o.play_warning = lacks_target
                        || g.play_warning(p, d).is_some()
                        || self.seat.is_corp()
                            && crate::corp_extra::selection::empty_trace(g, p, d);
                    o.secondary |= o.play_warning;
                }
            }
            Install { uid, server, cost } => {
                o.server = server.clone();
                if let Some(p) = g.piece(*uid) {
                    if o.pick_purpose == Some(PickPurpose::Install) {
                        if let Some(charge) = g.install_charge(p, *cost) {
                            o.credit_cost = charge.into();
                        }
                        // Bind the promised counters to this destination. The
                        // selected copy and operation have distinct handles.
                        use crate::corp_extra::orders::install;
                        if self.seat.is_corp()
                            && let Some(source) = g.install_destination(p)
                            && let Some(after) = install::terms(g, source).after
                            && let Some(trace7_cards::orders::Benefit::Advance(n)) =
                                after(install::context(g, source))
                        {
                            o.interaction = Some(Interaction::AddCounters(n));
                        }
                    } else {
                        o.target(self, *uid);
                        if !self.seat.is_corp()
                            && server.is_none()
                            && p.id.card().kind == trace7_catalog::Kind::Program
                            && runner::needs_memory(g, p, &[])
                        {
                            let choices = runner::replacement_options(g, p, &[])
                                .filter(|old| !runner::needs_memory(g, p, &[old.uid]))
                                .map(|old| g.handle(old))
                                .collect();
                            o.interaction = Some(Interaction::ReleaseProgram(choices));
                        }
                        o.play_warning = g.no_ice_to_mark(p);
                    }
                }
            }
            Rez { uid, cost } => {
                o.target(self, *uid);
                if self.seat.is_corp()
                    && let Some(p) = g.piece(*uid)
                {
                    o.rez = self.rez_terms(p, *cost);
                }
            }
            Advance(uid) | Score(uid) | Trash { uid, .. } => {
                o.target(self, *uid);
            }
            Ability { uid, index } => {
                if let Some(p) = g.piece(*uid) {
                    o.ability(self, p, *index);
                    o.play_warning |= lacks_target;
                    o.secondary |= lacks_target;
                }
            }
            Run(server) => {
                o.server = Some(server.clone());
            }
            Purge => {
                o.empty_purge = !g.has_purge_effect();
            }
            Name(id) => {
                o.id = Some(*id);
                use trace7_cards::selection::RunnerPile;
                if let Some(prompt) = g.prompt
                    && matches!(
                        prompt.effect,
                        Effect::RunnerPile(RunnerPile::OmitStartingCard)
                    )
                {
                    o.question = Some(trace7_cards::TurnQuestion::Instruction(prompt.effect));
                }
            }
            Answer(yes) => {
                o.answer(g, *yes);
                if o.answer.is_none() && o.mode.is_none() {
                    o.alternative = Some(Box::new(crate::observation::Alternative::Branch(*yes)));
                }
                if self.seat.is_corp()
                    && let Some(prompt) = g.prompt
                    && let Effect::RezOrTrash(cost) = prompt.effect
                    && let Some(p) = g.piece(prompt.source)
                {
                    o.question = Some(trace7_cards::TurnQuestion::Instruction(prompt.effect));
                    if *yes {
                        o.rez = self.rez_terms(p, cost);
                    }
                }
            }
            Both(gain) => o.mode(crate::terms::Reply::sequence(*gain)),
            Encounter(c) => o.encounter(self, *c),
            Funding(amount) | Bid(amount) => o.amount = Some(i64::from(*amount)),
            Deposit(amount) => {
                o.amount = Some(i64::from(*amount));
                if let Some(prompt) = g.prompt {
                    o.target(self, prompt.source);
                    o.question = Some(trace7_cards::TurnQuestion::Instruction(prompt.effect));
                }
            }
            Prevent(n) => {
                o.amount = Some(*n as i64);
                o.pick_purpose = Some(PickPurpose::PreventDamage);
            }
            RaidPayout(payload) => o.mode(match payload {
                trace7_heist::Payload::Sell => "sell",
                trace7_heist::Payload::Publish => "publish",
            }),
        }
        result
    }
}
