//! Corp paid abilities, optional triggers and grouped selections. The queue
//! contains the remaining instructions, including any subsequent choices.
pub(crate) mod batches;
pub(crate) mod conditions;
mod forfeiture;
use crate::{Action, Effect, Event, Game, Kind, Piece, Result, Side::Corp, Uid, definition};
use trace7_cards::{
    CorpEffect::{self, *},
    Cost,
    orders::{Batch as Group, Search},
};

/// Smart policy may submit a forced answer to a live, legal Corp prompt.
/// Search windows with information to review remain visible even when the
/// only remaining action is to close the window. Optional decisions belong
/// to the reaction policy, which requires the card's explicit consent.
pub(crate) fn automatic_choice(g: &Game, menu: &[Action]) -> bool {
    if g.side != Corp
        || g.phase != crate::Phase::Choice
        || g.funding.is_some()
        || g.prevention.is_some()
    {
        return false;
    }
    let Some(prompt) = g.prompt else { return false };
    use trace7_cards::{Dividend, Orders as Order, Origin};
    match (prompt.effect, menu) {
        (
            Effect::RezFree | Effect::Corp(ResolveDividend(Dividend::InstallFromArchives)),
            [Action::Select(_)],
        ) => true,
        (
            Effect::Corp(Orders(Order::InstallFrom(
                Origin::Top(_) | Origin::Deck | Origin::Search,
            ))),
            _,
        ) => false,
        (
            Effect::Corp(Orders(_) | DenyRunWithRez { selected: None } | SelectCards(_)),
            [Action::Answer(false)],
        ) => true,
        _ => false,
    }
}

impl Game {
    /// A granted play waives only the click for taking the action.
    pub(crate) fn can_grant_operation(&self, p: &Piece) -> bool {
        p.id.card().kind == Kind::Operation
            && self.can_play_with_clicks(p.id, self.play_clicks(p.id).saturating_sub(1))
            && self.corp.credits >= self.operation_cost(p.id)
            && (!definition(p.id).is_some_and(|d| d.variable_play_cost())
                || self
                    .corp
                    .hand
                    .iter()
                    .chain(&self.corp.deck)
                    .chain(&self.corp.resolving)
                    .any(|q| q.uid == p.uid))
    }

    pub(crate) fn play_operation(&mut self, uid: Uid) -> Result<()> {
        self.play_granted_operation(uid, None)
    }

    /// Bind the grant before paying so the operation owns its cost and
    /// subsequent choices, including transactions replayed from Archives.
    fn play_granted_operation(
        &mut self,
        uid: Uid,
        remove_after: Option<trace7_cards::Removal>,
    ) -> Result<()> {
        let played = crate::Source::from(
            self.piece(uid)
                .filter(|p| self.can_grant_operation(p))
                .ok_or("Cannot play this operation")?,
        );
        let id = played.print;
        self.start_granted_play(uid);
        self.spend(Corp, self.play_clicks(id).saturating_sub(1))?;
        let cost = self.operation_cost(id);
        crate::pay::play(self, played, cost)?;
        if definition(id).is_some_and(|d| d.variable_play_cost()) {
            return orders::choose_amount(self, uid);
        }
        let from = self.operation_origin(uid);
        let card = self.take(uid)?;
        self.play_with_costs(card, remove_after, false, from)
    }

    fn operation_origin(&self, uid: Uid) -> crate::Location {
        // A search removes its target from R&D to shuffle, then resolves
        // the same play (possibly after a variable cost selection).
        match self.location_before_move(uid) {
            crate::Location::Resolving => crate::Location::Other,
            other => other,
        }
    }
}

fn currents(g: &Game) -> impl Iterator<Item = &Piece> {
    g.corp
        .hand
        .iter()
        .chain(&g.corp.discard)
        .filter(|p| p.id.card().has_subtype("current") && g.can_grant_operation(p))
}

/// The agenda's own text and all matching observers resolve in a single
/// Corp window, before the Runner's score reactions. Match local observers
/// to the server the agenda left, even if a later effect moves a card.
pub(crate) fn score_reactions(
    g: &mut Game,
    agenda: Uid,
    origin: Option<usize>,
    first: bool,
    waited: bool,
) -> Result<()> {
    let mut sources = Vec::new();
    let mut observers = Vec::new();
    let mut add = |p: &Piece, event| {
        if g.matches_trigger(p, event) {
            sources.push(p.uid);
            if event != Event::Scored {
                observers.push((p.uid, event));
            }
        }
    };
    let scored = g.piece(agenda).ok_or("Missing scored agenda")?;
    add(scored, Event::Scored);
    add(&g.corp.identity, Event::Scored);
    if !g
        .corp
        .scored
        .iter()
        .any(|p| p.uid != agenda && p.id.card().title == scored.id.card().title)
    {
        add(&g.corp.identity, Event::FirstScoredTitle);
    }
    if waited {
        add(&g.corp.identity, Event::ScoredWithoutInstallOrAdvance);
    }
    for (i, site) in g.servers.iter().enumerate() {
        for p in site.root.iter().filter(|p| p.rezzed) {
            add(p, Event::AgendaScored);
            if first {
                add(p, Event::FirstAgenda);
            }
            if Some(i) == origin {
                add(p, Event::ScoredFromServer);
            }
        }
        if Some(i) == origin {
            for p in site
                .ice
                .iter()
                .filter(|p| p.rezzed)
                .chain(g.persistent_observers(&site.id, Event::ScoredFromServer))
            {
                add(p, Event::ScoredFromServer);
            }
        }
    }
    for p in g
        .scored_agendas(Corp)
        .chain(g.current(Corp))
        .chain(g.archive_observers(Event::AgendaScored))
    {
        add(p, Event::AgendaScored);
    }
    g.order_triggers_on(Event::Scored, Some(agenda), sources, observers)
}

/// A steal creates one simultaneous window. Match every instruction before
/// either player acts, including observers whose conditions depend on where
/// the stolen card came from or what happened earlier this turn.
pub(crate) fn steal_reactions(
    g: &mut Game,
    agenda: Uid,
    origin: Option<usize>,
    first_steal: bool,
    suppressed: bool,
) -> Result<()> {
    use crate::{runner, triggers::CorpInstruction};
    use Event::{AgendaStolen, FirstAgenda, FirstInterference, Stolen, StolenFromServer};

    let first_agenda = first_steal && !g.scored_this_turn;
    let first_interference = first_steal && !g.trashed_corp_this_turn;
    let mut corp = Vec::new();
    let mut add = |p: &Piece, event| {
        if g.matches_subject(p, event, Some(agenda)) {
            corp.push(CorpInstruction::new(p.uid, event));
        }
    };
    if !suppressed {
        add(g.piece(agenda).ok_or("Missing stolen agenda")?, Stolen);
    }
    add(&g.corp.identity, Stolen);
    if first_interference {
        add(&g.corp.identity, FirstInterference);
    }
    for (i, site) in g.servers.iter().enumerate() {
        for p in site.ice.iter().chain(&site.root).filter(|p| p.rezzed) {
            add(p, AgendaStolen);
            if first_agenda {
                add(p, FirstAgenda);
            }
            if origin == Some(i) {
                add(p, StolenFromServer);
            }
        }
    }
    for p in g.scored_agendas(Corp) {
        add(p, AgendaStolen);
    }
    if let Some(i) = origin {
        for p in g.persistent_observers(&g.servers[i].id, StolenFromServer) {
            add(p, StolenFromServer);
        }
    }
    let mut runner = Vec::new();
    for p in runner::active(g) {
        runner.extend(runner::Trigger::new(g, p, Stolen, Some(agenda)));
        if first_interference {
            runner.extend(
                runner::Trigger::new(g, p, FirstInterference, Some(agenda))
                    .map(|t| t.in_window(Stolen)),
            );
        }
    }
    // The active player's instructions resolve first on the effect stack.
    if g.active == Corp {
        runner::queue_observers(g, runner)?;
        g.queue_instructions(Stolen, Some(agenda), corp);
    } else {
        g.queue_instructions(Stolen, Some(agenda), corp);
        runner::queue_observers(g, runner)?;
    }
    Ok(())
}

fn paid_sources(g: &Game) -> impl Iterator<Item = &Piece> {
    std::iter::once(&g.corp.identity).chain(
        g.corp_targets()
            .filter(|p| p.rezzed && !g.suppressed(p.uid))
            .chain(g.scored_sources())
            .chain(g.copied_agenda()),
    )
}

pub(crate) fn paid_options(g: &Game, out: &mut Vec<Action>) {
    for source in paid_sources(g) {
        crate::eligibility::offer(g, source, out);
    }
}

fn paid_ability(g: &Game, uid: Uid, index: usize) -> Option<&'static trace7_cards::Ability> {
    let source = paid_sources(g).find(|p| p.uid == uid)?;
    crate::eligibility::paid(g, source, index)
}

pub(crate) fn is_paid(g: &Game, uid: Uid, index: usize) -> bool {
    paid_ability(g, uid, index).is_some()
}

pub(crate) fn paid(g: &mut Game, uid: Uid, index: usize) -> Result<()> {
    let ability = paid_ability(g, uid, index).ok_or("Expected a paid Corp ability")?;
    if ability.mark_on_activation() {
        let serial = g.serial;
        g.piece_mut(uid).ok_or("Missing ability source")?.used = Some(serial);
    }
    if ability.requirement == Some(trace7_cards::ability::Requirement::OncePerRun) {
        g.run.as_mut().ok_or("Missing run")?.activated.push(uid);
    }
    let source = g.piece(uid).ok_or("Missing ability source")?;
    let cash_out = ability.cash_out_effect(g.ability_counters(source));
    let effects = if cash_out.is_some() {
        cash_out.as_slice()
    } else {
        ability.effects()
    };
    match ability.cost {
        Cost::Pay(n) | Cost::TrashAndPay(n) => {
            g.pay_pool(
                Corp,
                n,
                crate::PaymentReason::Ability {
                    source: uid,
                    stealth: false,
                },
            )?;
            if matches!(ability.cost, Cost::TrashAndPay(_)) {
                return g.trash_for_corp_ability(uid, effects);
            }
        }
        Cost::Power(n) => g.spend_power(uid, n)?,
        Cost::TrashAfterSelection | Cost::SelectPayment => {}
        Cost::TrashGrip => {
            return selection::apply(g, uid, None, trace7_cards::Selection::TrashFromHq);
        }
        Cost::TrashAndAdvance(n) => {
            if n > 0 {
                g.spend_advancement(uid, n)?;
            }
            return g.trash_for_corp_ability(uid, effects);
        }
        // Transfers spend when a legal target is chosen, never on opening
        // the picker or a second time when a pending choice resumes.
        Cost::Advancement(n) if orders::transfers_advancement(g, uid, n) => {}
        Cost::Advancement(n) => g.spend_advancement(uid, n)?,
        Cost::Agenda(n) => {
            let payment = g.pay_agenda(uid, n)?;
            return g.during_event(payment, |g| g.effects(Corp, uid, effects));
        }
        Cost::ForfeitSelf => {
            // Forfeit reactions must finish before the paid consequence.
            g.effects(Corp, uid, ability.effects())?;
            return g.forfeit(uid);
        }
        Cost::RemoveSelf => g.remove_from_game(uid)?,
        Cost::TrashTarget => {
            g.effects(Corp, uid, ability.effects())?;
            return selection::apply(
                g,
                uid,
                None,
                trace7_cards::Selection::Installed { margin: 0 },
            );
        }
        Cost::RemoveTag => {
            g.effects(Corp, uid, ability.effects())?;
            let purpose = matches!(ability.effects(), [Effect::Corp(EndRun)])
                .then_some(crate::TagPurpose::EndRun);
            return g.pay_tags(Corp, 1, purpose);
        }
        _ => return Err("Unavailable paid ability"),
    }
    g.effects(Corp, uid, effects)
}

mod build;
pub(crate) mod dividends;
pub mod orders;
pub mod selection;

impl Game {
    pub fn has_purge_effect(&self) -> bool {
        self.runner.identity.virus > 0
            || self.corp.identity.virus > 0
            || self.installed().any(|p| p.virus > 0)
            || self
                .current(crate::Side::Runner)
                .is_some_and(|p| self.matches_trigger(p, Event::Purged))
            || self
                .rig
                .iter()
                .any(|p| p.faceup && self.matches_trigger(p, Event::Purged))
            || (!self.purged
                && self
                    .scored_agendas(Corp)
                    .any(|p| self.matches_trigger(p, Event::Purged)))
    }

    pub(crate) fn purge(&mut self) -> Result<()> {
        self.purge_for(0)
    }

    pub(crate) fn purge_for(&mut self, click_cost: u8) -> Result<()> {
        if click_cost > 0 {
            self.spend(Corp, click_cost)?;
        }
        // Compute the simultaneous removals against the original hosted
        // position, in the public order of Corp slots, rig and identities.
        let removals = self
            .corp_targets()
            .chain(&self.rig)
            .chain([&self.corp.identity, &self.runner.identity])
            .filter(|p| p.virus > 0)
            .filter_map(|p| {
                let keep = crate::runner::program_hosts::rules(self, p)
                    .map_or(0, |host| host.protected_virus);
                (p.virus > keep).then_some((crate::Source::from(p), p.virus - keep))
            })
            .collect::<Vec<_>>();
        let mut removed = 0i16;
        for &(card, n) in &removals {
            let holder = self.piece_mut(card.uid).ok_or("Missing virus holder")?;
            holder.virus -= n;
            holder.empty.virus = holder.virus == 0;
            removed = removed.saturating_add(n);
        }
        self.record_occurrence(crate::Occurrence::Purged {
            removed: removals,
            click_cost,
        });
        self.runner_state.purged_counters = removed;
        if !std::mem::replace(&mut self.purged, true) {
            self.scored_reactions(Event::Purged, false)?;
        }
        crate::runner::notify(self, Event::Purged)
    }
}

pub(crate) fn pass_discount(g: &Game) -> Option<(&'static str, i16)> {
    if g.suppressed(g.corp.identity.uid) {
        return None;
    }
    definition(g.corp.identity.id)?
        .modifiers
        .iter()
        .find_map(|m| match *m {
            trace7_cards::Modifier::PassRezDiscount { subtype, amount } => Some((subtype, amount)),
            _ => None,
        })
}

/// A discounted rez still requires all additional costs. In particular the
/// quote can disappear while the triggering ice's reactions are pending.
fn discounted_rezzes(g: &Game) -> impl Iterator<Item = (Uid, i16)> + '_ {
    let discount = pass_discount(g);
    g.servers
        .iter()
        .flat_map(|s| s.ice.iter().chain(&s.root))
        .filter_map(move |p| {
            let (kind, amount) = discount?;
            if !g.corp_has_type(p, kind) {
                return None;
            }
            g.discounted_rez_cost(p, amount).map(|fee| (p.uid, fee))
        })
}

pub(crate) fn installable_ice(g: &Game) -> impl Iterator<Item = &Piece> {
    g.corp
        .hand
        .iter()
        .chain(&g.corp.discard)
        .filter(|p| p.id.card().kind == Kind::Ice && g.install_destinations(p).next().is_some())
}

fn building_site(g: &Game, previous: Option<Uid>) -> Option<&str> {
    match previous {
        None => Some("new"),
        Some(uid) => subject_server(g, uid),
    }
}

fn build_candidates(g: &Game, previous: Option<Uid>) -> impl Iterator<Item = &Piece> {
    let destination = building_site(g, previous);
    g.corp.hand.iter().chain(&g.corp.discard).filter(move |p| {
        matches!(
            p.id.card().kind,
            Kind::Agenda | Kind::Asset | Kind::Ice | Kind::Upgrade
        ) && g
            .install_destinations(p)
            .any(|(site, _)| Some(site.as_ref()) == destination)
    })
}

fn subject_server(g: &Game, target: Uid) -> Option<&str> {
    g.servers
        .iter()
        .find(|s| s.root.iter().chain(&s.ice).any(|p| p.uid == target))
        .map(|s| s.id.as_str())
}

fn resource(p: &Piece) -> bool {
    p.faceup && p.id.card().kind == Kind::Resource
}

pub(crate) fn recovery_target(g: &Game, source: Uid, p: &Piece) -> bool {
    let rule = g
        .piece(source)
        .and_then(|s| definition(s.id))
        .and_then(|d| d.order_rule);
    match rule {
        Some(trace7_cards::orders::Rule::SearchSubtypes(kinds)) => {
            kinds.iter().any(|kind| g.corp_has_type(p, kind))
        }
        _ => true,
    }
}

/// Keep the physical copies, but never offer a private search in shuffle order.
fn select_by_print<'a>(cards: impl Iterator<Item = &'a Piece>, out: &mut Vec<Action>) {
    let mut choices: Vec<_> = cards.collect();
    choices.sort_by_key(|p| p.id.name());
    out.extend(choices.into_iter().map(|p| Action::Select(p.uid)));
}

fn targets(g: &Game, source: Uid, effect: CorpEffect) -> impl Iterator<Item = &Piece> {
    let choices: &[Piece] = match effect {
        Batch(Group::RevealTrashHq(_)) => &g.corp.hand,
        Batch(Group::RevealFacedownAndShuffle(_)) => &g.corp.discard,
        Batch(Group::OrderIce { first }) => g
            .servers
            .iter()
            .find(|s| s.ice.first().is_some_and(|p| p.uid == first))
            .map_or(&[][..], |s| s.ice.as_slice()),
        Batch(Group::RunnerTrashKind { .. }) => &g.rig,
        Batch(Group::OrderTop(_) | Group::ExchangeHand(_)) => &g.corp.hand,
        Batch(Group::ExchangeArchives(_)) => &g.corp.discard,
        Batch(Group::ShuffleRig(_) | Group::SelectRig(_)) => &g.rig,
        Batch(Group::RecoverFromArchives(_)) => &g.corp.discard,
        Batch(
            Group::GrantFromHq { .. }
            | Group::RevealHq { .. }
            | Group::TrashHq { .. }
            | Group::DiscardHq(_),
        ) => &g.corp.hand,
        Batch(Group::RecycleArchives(_) | Group::RecoverFacedown(_)) => &g.corp.discard,
        Batch(Group::RecycleAgendas(_)) => &g.corp.hand,
        Batch(Group::TrashExceptProgram(_) | Group::TrashInstalledKind { .. }) => &g.rig,
        TrashFromHand
        | DiscardAny
        | ShuffleOneFromHq
        | ShuffleFromHand(_)
        | ShuffleUpToFromHand(_)
        | Batch(Group::ShuffleHand { .. } | Group::BottomHq) => &g.corp.hand,
        ShuffleInstalledForSteal(_) => &g.rig,
        ReturnToGrip(_) | TrashRig { .. } | TrashPrograms(_) => &g.rig,
        OptionalAgendaCounter | Forfeit { .. } => &g.corp.scored,
        Batch(Group::TakeFromRd(n) | Group::PartitionRd(n)) => {
            &g.corp.deck[..usize::from(n).min(g.corp.deck.len())]
        }
        Batch(Group::StageFacedown(_) | Group::ShuffleStaged(_) | Group::TopStaged) => {
            &g.corp.discard
        }
        Recycle(_)
        | RecycleIfChosen(_)
        | BottomFromArchives { .. }
        | TopFromArchives
        | OptionalRecover => &g.corp.discard,
        ToHq(s) if s.from_archives() => &g.corp.discard,
        OptionalTrashResource
        | OptionalTrashTrojan
        | TrashResources { .. }
        | TrashResourceOrLose(_) => &g.rig,
        RevealNonAgenda | ToHq(_) => &g.corp.deck,
        _ => &[],
    };
    let ice_subtype = match effect {
        Batch(op @ Group::TrashRezzed { .. }) => batches::plan(g, source, op).ice_subtype,
        _ => None,
    };
    let installed = matches!(
        effect,
        Batch(
            Group::Advance { .. }
                | Group::Derez
                | Group::TrashRezzed { .. }
                | Group::SelectRezzed { .. }
                | Group::TrashExceptProgram(_)
        )
    );
    choices
        .iter()
        .chain(installed.then(|| g.corp_targets()).into_iter().flatten())
        .chain(
            matches!(effect, Batch(Group::RecycleAgendas(_)))
                .then_some(&g.corp.discard)
                .into_iter()
                .flatten(),
        )
        .filter(move |p| {
            !g.selected.contains(&p.uid)
                && match effect {
                    Forfeit { .. } => p.forfeitable(),
                    Batch(Group::ShuffleStaged(_) | Group::TopStaged) => {
                        g.staged_archives.contains(&p.uid)
                    }
                    Batch(Group::Advance { .. }) => g.advanceable(p),
                    Batch(Group::GrantFromHq { class, .. }) => {
                        p.id.card().kind == Kind::Ice
                            && class
                                .subtype()
                                .is_none_or(|subtype| p.id.card().has_subtype(subtype))
                    }
                    Batch(Group::RecycleAgendas(_)) => p.id.card().kind == Kind::Agenda,
                    Batch(Group::RecoverFacedown(_) | Group::RevealFacedownAndShuffle(_)) => {
                        !p.faceup
                    }
                    Batch(Group::TrashInstalledKind { kind, .. }) => {
                        p.faceup && p.id.card().kind == kind
                    }
                    Batch(Group::TrashExceptProgram(_)) => {
                        !p.faceup || p.id.card().kind != Kind::Program
                    }
                    Batch(Group::SelectRezzed { kind, .. }) => p.id.card().kind == kind && p.rezzed,
                    Batch(Group::Derez) => p.rezzed && !p.fixed_installation(),
                    Batch(Group::RunnerTrashKind { kind, .. }) => {
                        p.faceup && p.id.card().kind == kind
                    }
                    Batch(Group::TrashRezzed { .. }) => {
                        p.id.card().side == Corp
                            && p.rezzed
                            && !p.immune_to_trash()
                            && !p.fixed_installation()
                            && ice_subtype.is_none_or(|subtype| {
                                p.id.card().kind == Kind::Ice && g.ice_has_type(p, subtype)
                            })
                    }
                    OptionalTrashResource => resource(p),
                    TrashResources { .. } | TrashResourceOrLose(_) => resource(p),
                    TrashPrograms(_) => p.faceup && p.id.card().kind == Kind::Program,
                    OptionalTrashTrojan => {
                        p.faceup
                            && p.id.card().kind == Kind::Program
                            && p.id.card().has_subtype("trojan")
                    }
                    RevealNonAgenda => p.id.card().kind != Kind::Agenda,
                    ToHq(Search::Sysops(_)) => {
                        p.id.card().has_subtype("sysop")
                            && !g.selected.iter().any(|&uid| {
                                g.piece(uid)
                                    .is_some_and(|q| q.id.card().title == p.id.card().title)
                            })
                    }
                    ToHq(Search::Copies { print, first }) => p.id == print && Some(p.uid) != first,
                    ToHq(Search::IceUnder { cost, .. }) => {
                        p.id.card().kind == Kind::Ice
                            && p.id.card().cost.unwrap_or_default() <= cost
                    }
                    ToHq(Search::RevealIce) => p.id.card().kind == Kind::Ice,
                    ToHq(Search::RecoverOperation) => p.id.card().kind == Kind::Operation,
                    ToHq(Search::AgendaOrOperation(_)) => {
                        matches!(p.id.card().kind, Kind::Agenda | Kind::Operation)
                    }
                    ToHq(Search::Agenda | Search::RevealAgenda) | OptionalAgendaCounter => {
                        p.id.card().kind == Kind::Agenda
                    }
                    _ => true,
                }
        })
}

fn score_abilities(g: &Game, source: Uid) -> impl Iterator<Item = Uid> {
    let excluded = g.piece(source).map(|p| p.id);
    // Only agendas have a when-scored ability here. A non-agenda can
    // observe a score while installed and later be worth points instead.
    g.scored_agendas(Corp).filter_map(move |p| {
        // An agenda copying another score may not copy its own print,
        // even if a second physical copy of it is in the score area.
        let rule = definition(p.id)?;
        (Some(p.id) != excluded && rule.triggers.iter().any(|t| t.on == Event::Scored))
            .then_some(p.uid)
    })
}

/// The legal move list doubles as authorization. No client-supplied identifier
/// is ever passed to a zone mutation without Game::apply checking this list.
pub fn partition(g: &Game, source: Uid) -> Option<trace7_cards::orders::Partition> {
    definition(g.piece(source)?.id)?.partition
}

pub fn trash_targets(g: &Game, kind: Kind) -> impl Iterator<Item = &Piece> {
    g.rig
        .iter()
        .filter(move |p| p.faceup && p.id.card().kind == kind)
}

pub(crate) fn options(g: &Game, source: Uid, effect: CorpEffect, out: &mut Vec<Action>) {
    match effect {
        ReplaceHeapTrash => {
            out.extend(
                g.runner_state
                    .heap_targets
                    .iter()
                    .map(|target| Action::Select(target.uid)),
            );
            out.push(Action::Answer(false));
            return;
        }
        Build(rule) => return build::options(g, source, rule, out),
        ChooseFace => {
            if let Some(d) = g.piece(source).and_then(|p| definition(p.id)) {
                out.extend(
                    (1..=d.identity_faces.len())
                        .map(|n| Action::CorpChoice(orders::Choice::Amount(n as i16))),
                );
            }
            return;
        }
        SpendDividend(_) | ResolveDividend(_) | ConfirmFreeInstall | FreeInstall => {
            return dividends::options(g, source, effect, out);
        }
        Batch(Group::ShuffleStaged(_) | Group::TopStaged) => {
            out.extend(
                g.staged_archives
                    .iter()
                    .filter(|uid| !g.selected.contains(uid))
                    .copied()
                    .map(Action::Select),
            );
            return;
        }
        Partition(group) => {
            let Some(split) = partition(g, source) else {
                return;
            };
            if let Some(mask) = group {
                out.extend(
                    [mask, split.complement(mask)]
                        .map(|m| Action::CorpChoice(orders::Choice::ChooseGroup(m))),
                );
            } else {
                out.extend(
                    split
                        .splits()
                        .map(|m| Action::CorpChoice(orders::Choice::Partition(m))),
                );
            }
            return;
        }
        RunnerTrash(kind) => {
            out.extend(trash_targets(g, kind).map(|p| Action::Select(p.uid)));
            return;
        }
        ExchangeStorage => {
            out.extend(g.corp.hand.iter().map(|p| Action::Select(p.uid)));
            return;
        }
        CounterOnScored(_) | SearchRezzed(_) => {
            out.extend([Action::Answer(true), Action::Answer(false)]);
            return;
        }
        FetchRezzed(id) => {
            out.extend(
                g.corp
                    .deck
                    .iter()
                    .filter(|p| p.id == id)
                    .map(|p| Action::Select(p.uid)),
            );
            out.push(Action::Answer(false));
            return;
        }
        PlayCurrent => {
            out.extend(currents(g).map(|p| Action::Select(p.uid)));
            out.push(Action::Answer(false));
            return;
        }
        InstallIceAnywhere => {
            out.extend(installable_ice(g).map(|p| Action::Select(p.uid)));
            return;
        }
        IcePosition => {
            if let Some(p) = g.piece(source) {
                for (server, _) in g.install_destinations(p) {
                    let outermost = g.server(&server).map_or(0, |s| s.ice.len());
                    for position in 0..=outermost {
                        out.push(Action::CorpChoice(orders::Choice::IceSlot {
                            server: server.to_string(),
                            position,
                        }));
                    }
                }
            }
            return;
        }
        PayOrTrashForEncounter { price, .. } => {
            out.push(Action::CorpChoice(orders::Choice::Decline));
            if g.corp.credits >= price {
                out.push(Action::CorpChoice(orders::Choice::Pay(price)));
            }
            if !g.corp.hand.is_empty() {
                out.push(Action::CorpChoice(orders::Choice::TrashFromHand));
            }
            return;
        }
        TrashForEncounter(_) => {
            out.extend(g.corp.hand.iter().map(|p| Action::Select(p.uid)));
            return;
        }
        BuildRemote { previous, .. } => {
            out.extend(build_candidates(g, previous).map(|p| Action::Select(p.uid)));
            out.push(Action::Answer(false));
            return;
        }
        TemporaryRez => {
            out.extend(g.temporary_rez_targets(source).map(Action::Select));
            return;
        }
        LeaseAttackedIce(_) => {
            out.extend([Action::Answer(true), Action::Answer(false)]);
            return;
        }
        RezAttackedIce(_) | DerezScheduledIce(_) => {
            let rez = matches!(effect, RezAttackedIce(_));
            out.extend(g.temporary_ice(rez).map(Action::Select));
            if rez {
                out.push(Action::Answer(false));
            }
            return;
        }
        ChooseHqAccess => {
            out.extend(crate::run::hq_candidates(g).map(Action::Select));
            return;
        }
        DiscountedSubtypeRez => {
            out.extend(discounted_rezzes(g).map(|(uid, _)| Action::Select(uid)));
            out.push(Action::Answer(false));
            return;
        }
        NameType => {
            use Kind::*;
            out.extend(
                [
                    Event, Program, Hardware, Resource, Asset, Ice, Operation, Upgrade, Agenda,
                    Identity,
                ]
                .map(|kind| Action::CorpChoice(orders::Choice::Type(kind))),
            );
            out.push(Action::CorpChoice(orders::Choice::Decline));
            return;
        }
        InstallAtSubject(uid) => {
            if let Some(site) = subject_server(g, uid) {
                out.extend(
                    g.corp
                        .hand
                        .iter()
                        .filter(|p| {
                            p.id.card().kind != Kind::Agenda
                                && g.install_destinations(p).any(|(id, cost)| {
                                    id == site && g.affordable_site(p.id, &id, cost)
                                })
                        })
                        .map(|p| Action::Select(p.uid)),
                );
            }
            out.push(Action::Answer(false));
            return;
        }
        OptionalTrashTopRd | OfferExposure { .. } => {
            out.extend([Action::Answer(true), Action::Answer(false)]);
            return;
        }
        PayToBottomGrip { .. } => {
            out.extend((0..=g.corp.credits).map(|n| Action::CorpChoice(orders::Choice::Amount(n))));
            out.push(Action::Answer(false));
            return;
        }
        ForfeitToRecover { .. } => {
            out.extend([Action::Answer(true), Action::Answer(false)]);
            return;
        }
        DenyRunWithRez { .. } => {
            if let Some(server) = g
                .chosen_servers
                .iter()
                .find(|x| x.0 == source)
                .and_then(|x| g.server(&x.1))
            {
                out.extend(
                    server
                        .ice
                        .iter()
                        .filter(|p| g.discounted_rez_cost(p, 0).is_some())
                        .map(|p| Action::Select(p.uid)),
                );
            }
            out.push(Action::Answer(false));
            return;
        }
        ChooseRunToDeny | ChooseServer { .. } | RedirectEncounter => {
            out.extend(
                g.servers
                    .iter()
                    .filter(|s| {
                        effect != RedirectEncounter
                            || g.run.as_ref().is_some_and(|r| s.id != r.server)
                    })
                    .map(|s| Action::Runner(crate::runner::Choice::Assign(Some(s.id.clone())))),
            );
            return;
        }
        MoveAdvancement(from) => {
            out.extend(
                g.corp_targets()
                    .filter(|p| from.map_or(p.advancement > 0, |uid| uid != p.uid))
                    .map(|p| Action::Select(p.uid)),
            );
            if from.is_none() {
                out.push(Action::Answer(false));
            }
            return;
        }
        SwapIce(first) => {
            let ice = g.servers.iter().flat_map(|s| &s.ice);
            if ice.clone().take(2).count() == 2 {
                out.extend(
                    ice.filter(|p| Some(p.uid) != first)
                        .map(|p| Action::Select(p.uid)),
                );
            }
            out.push(Action::Answer(false));
            return;
        }
        AlternateTrash { side, .. } => {
            out.extend(alternate_trash_targets(g, side).map(|p| Action::Select(p.uid)));
            out.push(Action::Answer(false));
            return;
        }
        Orders(rule) => return orders::options(g, source, rule, out),
        SelectCards(rule) => return selection::options(g, source, rule, out),
        Attach(host) => {
            out.extend(conditions::targets(g, host).map(Action::Select));
            return;
        }
        ForfeitCost => {
            out.extend(g.forfeit_cost_targets().map(|p| Action::Select(p.uid)));
            return;
        }
        AdvanceTimes { target: None, .. } => {
            out.extend(forfeiture::targets(g).map(Action::Select));
            return;
        }
        RepeatScore { optional } => {
            out.extend(score_abilities(g, source).map(Action::Select));
            if optional {
                out.push(Action::Answer(false));
            }
            return;
        }
        DerezOtherIceForCredits(_) => {
            out.extend(other_ice(g).map(|p| Action::Select(p.uid)));
            out.push(Action::Answer(false));
            return;
        }
        OptionalDerez | DerezToLockIceAbilities => {
            out.extend(derez_targets(g, source).map(|p| Action::Select(p.uid)));
            out.push(Action::Answer(false));
            return;
        }
        AdvanceIce(_)
        | OptionalAdvance { .. }
        | OptionalPaidAdvance(_)
        | MatchAdvancementOnOtherIce => {
            out.extend(advance_targets(g, source, effect).map(|p| Action::Select(p.uid)));
            if !matches!(effect, AdvanceIce(_)) {
                out.push(Action::Answer(false));
            }
            return;
        }
        _ => {}
    }
    if matches!(
        effect,
        OptionalSearchNonAgenda | OptionalTagForCredits { .. }
    ) {
        out.extend([Action::Answer(true), Action::Answer(false)]);
        return;
    }
    if matches!(effect, ToHq(s) if !s.from_archives())
        || matches!(
            effect,
            RevealNonAgenda | Batch(Group::TakeFromRd(_) | Group::PartitionRd(_))
        )
    {
        select_by_print(targets(g, source, effect), out);
    } else {
        out.extend(
            targets(g, source, effect)
                .filter(|p| {
                    effect != ToHq(Search::RevealMatchingArchives) || recovery_target(g, source, p)
                })
                .map(|p| Action::Select(p.uid)),
        );
    }
    if !matches!(
        effect,
        TrashFromHand
            | BottomFromArchives {
                optional: false,
                ..
            }
            | Batch(Group::OrderIce { .. } | Group::OrderTop(_))
            | Batch(
                Group::RevealTrashHq(_)
                    | Group::ExchangeHand(_)
                    | Group::ExchangeArchives(_)
                    | Group::ShuffleRig(_)
                    | Group::SelectRig(_)
                    | Group::StageFacedown(_)
            )
            | Batch(
                Group::RecycleArchives(_)
                    | Group::RecoverFacedown(_)
                    | Group::SelectRezzed { .. }
                    | Group::TrashExceptProgram(_)
                    | Group::TrashInstalledKind { .. }
                    | Group::DiscardHq(_)
            )
            | Forfeit { .. }
            | TrashRig { .. }
            | TrashPrograms(_)
            | ShuffleInstalledForSteal(_)
            | ShuffleOneFromHq
            | ShuffleFromHand(_)
            | ReturnToGrip(_)
            | TrashResources {
                optional: false,
                ..
            }
    ) && !matches!(effect, ToHq(search) if !search.optional())
    {
        out.push(Action::Answer(false));
    }
}

/// These instructions share the same resolution path. Only a group
/// accepts a single request containing multiple picks. A group remains
/// a group even when the position leaves just one target.
enum Selection {
    Single,
    Group(usize),
}

impl Selection {
    fn batch(g: &Game, source: Uid, batch: Group) -> Self {
        use trace7_cards::orders::BatchLimit;
        let available = || g.selected.len() + targets(g, source, Batch(batch)).count();
        let count = match batch.limit() {
            BatchLimit::Single => return Self::Single,
            BatchLimit::All => available(),
            BatchLimit::UpTo(max) => available().min(usize::from(max)),
            BatchLimit::Exchange(max) => {
                available().min(usize::from(max)).min(g.corp.discard.len())
            }
            BatchLimit::Require(n) => {
                let n = usize::from(n);
                if available() >= n { n } else { 0 }
            }
        };
        Self::Group(count)
    }

    fn classify(g: &Game, source: Uid, effect: CorpEffect) -> Option<Self> {
        let count = match effect {
            Batch(batch) => return Some(Self::batch(g, source, batch)),
            TrashFromHand
            | ShuffleOneFromHq
            | TopFromArchives
            | BottomFromArchives { count: 1, .. }
            | Forfeit { count: 1, .. }
            | TrashResources { count: 1, .. } => return Some(Self::Single),
            DiscardAny | ShuffleUpToFromHand(None) => g.corp.hand.len(),
            ReturnToGrip(n) => g.rig.len().min(usize::from(n)),
            TrashRig { count, .. } => g.rig.len().min(usize::from(count)),
            TrashPrograms(count) => {
                usize::from(count).min(g.selected.len() + targets(g, source, effect).count())
            }
            Forfeit { count, .. } if count > 1 => {
                g.corp.forfeitable_agendas().count().min(usize::from(count))
            }
            TrashResources { count, .. } if count > 1 => g
                .rig
                .iter()
                .filter(|p| resource(p))
                .take(usize::from(count))
                .count(),
            ShuffleFromHand(n) | ShuffleUpToFromHand(Some(n)) => {
                g.corp.hand.len().min(usize::from(n))
            }
            ToHq(Search::Sysops(count)) => {
                let mut titles = std::collections::BTreeSet::new();
                targets(g, source, effect).for_each(|p| {
                    titles.insert(p.id.card().title.as_str());
                });
                usize::from(count).min(g.selected.len() + titles.len())
            }
            ToHq(Search::Copies { .. }) => g.selected.len() + targets(g, source, effect).count(),
            ToHq(Search::Many { count, .. } | Search::UpTo(count)) => {
                g.corp.deck.len().min(usize::from(count))
            }
            Recycle(n) | RecycleIfChosen(n) | BottomFromArchives { count: n, .. } => {
                g.corp.discard.len().min(usize::from(n))
            }
            _ => return None,
        };
        Some(Self::Group(count))
    }
}

/// Public progress and multi-pick submission use the same bound as
/// resolution. Steal costs and temporary ice have dedicated resolvers,
/// but also allow several choices in one authenticated request.
pub fn group_limit(g: &Game, source: Uid, effect: CorpEffect) -> Option<usize> {
    match effect {
        ShuffleInstalledForSteal(count) => Some(usize::from(count)),
        RezAttackedIce(n) | DerezScheduledIce(n) => {
            let available = g.temporary_ice(matches!(effect, RezAttackedIce(_))).count();
            Some((g.selected.len() + available).min(usize::from(n)))
        }
        _ => match Selection::classify(g, source, effect)? {
            Selection::Single => None,
            Selection::Group(limit) => Some(limit),
        },
    }
}

/// Some effects move a card to HQ *before* shuffling. Preserve this order
/// because each move to a private zone generates a fresh handle.
fn to_hq(g: &mut Game, effect: CorpEffect, found: Vec<Piece>) {
    let search = effect == RevealNonAgenda || matches!(effect, ToHq(s) if !s.from_archives());
    let direct = matches!(
        effect,
        ToHq(
            Search::Copies { .. }
                | Search::Sysops(_)
                | Search::Unrestricted
                | Search::Agenda
                | Search::RevealIce
                | Search::UpTo(_)
        )
    );
    let from = if search {
        crate::Location::Deck
    } else {
        crate::Location::Discard
    };
    let reveal = !found.is_empty()
        && matches!(
            effect,
            RevealNonAgenda
                | ToHq(
                    Search::AgendaOrOperation(_)
                        | Search::IceUnder { .. }
                        | Search::Copies { .. }
                        | Search::Sysops(_)
                        | Search::Reveal
                        | Search::Agenda
                        | Search::RevealAgenda
                        | Search::RevealIce
                        | Search::RevealMatchingArchives
                        | Search::RecoverOperation
                        | Search::Many { reveal: true, .. }
                )
        );
    // The group is revealed once. Only a single-card reveal identifies
    // the physical copy that moved next. Never pair duplicates by title.
    let single = reveal && found.len() == 1;
    let mut allocation = None;
    if search && !direct {
        if single {
            allocation = g.allocate_selected(&found[0]);
        }
        g.shuffle(Corp);
    }
    let receipt = if reveal {
        let by_source = matches!(effect, ToHq(Search::IceUnder { archives: true, .. }));
        let ids = found.iter().map(|p| p.id).collect();
        g.reveal_group(Corp, ids, Some(from.clone()), by_source)
    } else {
        None
    };
    for p in found {
        if single {
            g.give_revealed_with_allocation(p, from.clone(), receipt, allocation.take());
        } else {
            g.give_to_hand(p, from.clone());
        }
    }
    if search && direct {
        g.shuffle(Corp);
    }
}

/// All targets stay in the original zone until the whole group is confirmed.
/// This permits restoring a partial selection without exposing the size or order
/// of hidden movements to the other seat. Empty optional recycling still shuffles.
fn group(g: &mut Game, source: Uid, effect: CorpEffect, answer: Option<Action>) -> Result<()> {
    let limit = match Selection::classify(g, source, effect).ok_or("Invalid Corp selection")? {
        Selection::Single => 1,
        Selection::Group(n) => n,
    };
    let done = match answer {
        Some(Action::Select(uid)) => {
            g.selected.push(uid);
            false
        }
        Some(Action::Answer(false)) => true,
        None => false,
        _ => return Err("Invalid group selection"),
    };
    // The last slot is implied. Progress still counts the whole ice row.
    let required = if matches!(effect, Batch(Group::OrderIce { .. })) {
        limit.saturating_sub(1)
    } else {
        limit
    };
    if !done && g.selected.len() < required && targets(g, source, effect).next().is_some() {
        let chooser = if matches!(
            effect,
            TrashRig { .. } | Batch(Group::RunnerTrashKind { .. })
        ) {
            crate::Side::Runner
        } else {
            Corp
        };
        return g.ask(chooser, Corp, source, Effect::Corp(effect));
    }
    if let TrashRig { publicity, .. } = effect {
        let chosen = std::mem::take(&mut g.selected);
        if !chosen.is_empty() && publicity > 0 {
            g.effects(Corp, source, &[Effect::BadPublicity(publicity)])?;
        }
        for uid in chosen {
            if g.rig.iter().any(|p| p.uid == uid) {
                g.trash_installed(Some(crate::Side::Runner), uid)?;
            }
        }
        return Ok(());
    }
    if let Forfeit {
        count,
        repeat_on_full,
    } = effect
    {
        let chosen = std::mem::take(&mut g.selected);
        // The queue is a stack. All forfeiture reactions resolve before
        // the list of surviving printed score abilities is offered.
        if repeat_on_full && chosen.len() == usize::from(count) {
            g.effects(
                Corp,
                source,
                &[Effect::Corp(RepeatScore { optional: false })],
            )?;
        }
        for &uid in &chosen {
            g.rez_card_payment(source, uid, crate::AdditionalRez::Forfeit);
        }
        return g.forfeit_group(&chosen);
    }
    if matches!(effect, ReturnToGrip(_)) {
        return g.return_selected(Corp, source);
    }
    if matches!(effect, TrashResources { .. } | TrashPrograms(_)) {
        let bypass = matches!(
            effect,
            TrashResources {
                unpreventable: true,
                ..
            }
        );
        for uid in std::mem::take(&mut g.selected) {
            if bypass {
                g.trash_unpreventable(Corp, uid)?;
            } else {
                g.trash_installed(Some(Corp), uid)?;
            }
        }
        return Ok(());
    }
    if matches!(effect, ToHq(_)) {
        // Move the chosen physical copies together. Neither player receives
        // information about the next card before the final selection.
        let mut found = Vec::with_capacity(g.selected.len());
        if let ToHq(Search::Copies {
            first: Some(uid), ..
        }) = effect
        {
            found.push(g.take(uid)?);
        }
        for uid in std::mem::take(&mut g.selected) {
            found.push(g.take(uid)?);
        }
        to_hq(g, effect, found);
        return Ok(());
    }
    if let Batch(batch) = effect {
        match batch {
            Group::GrantFromHq { .. } => {
                // Only now commit the reveal. The selected copies remain
                // in HQ, and the printed row survives them leaving HQ.
                for uid in std::mem::take(&mut g.selected) {
                    let id = g.piece(uid).ok_or("Missing card in HQ")?.id;
                    g.reveal_by_corp(id);
                    if definition(id).is_some_and(|d| d.granted.is_some()) {
                        crate::run::grant(g, source, id)?;
                    }
                }
                return Ok(());
            }
            Group::TrashHq { .. }
            | Group::TrashRezzed { .. }
            | Group::RevealHq { .. }
            | Group::Derez
            | Group::RevealFacedownAndShuffle(_)
            | Group::RecycleArchives(_)
            | Group::SelectRezzed { .. }
            | Group::SelectRig(_)
            | Group::StageFacedown(_)
            | Group::ShuffleStaged(_)
            | Group::TopStaged
            | Group::TakeFromRd(_)
            | Group::PartitionRd(_)
            | Group::BottomHq
            | Group::ShuffleHand { .. }
            | Group::RecycleAgendas(_) => return batches::commit(g, source, batch, limit),
            Group::OrderTop(_) => {
                for uid in std::mem::take(&mut g.selected).into_iter().rev() {
                    g.place_hand_on_deck(uid)?;
                }
                return Ok(());
            }
            Group::OrderIce { first } => {
                let site = g
                    .servers
                    .iter()
                    .position(|s| s.ice.first().is_some_and(|p| p.uid == first))
                    .ok_or("Missing ice row")?;
                for (idx, chosen) in std::mem::take(&mut g.selected).into_iter().enumerate() {
                    let here = g.servers[site].ice.get(idx).ok_or("Missing ice slot")?.uid;
                    if here != chosen {
                        crate::runner::exchange(g, chosen, here)?;
                    }
                }
                return Ok(());
            }
            Group::RunnerTrashKind { per, .. } => {
                let targets = std::mem::take(&mut g.selected);
                return crate::runner::protect::Batch::for_credits(
                    crate::Side::Runner,
                    targets,
                    source,
                    per,
                )
                .offer(g);
            }
            Group::DiscardHq(_) => {
                for uid in std::mem::take(&mut g.selected) {
                    let mut p = g.take(uid)?;
                    p.faceup = false;
                    g.discard_card(p);
                }
                return Ok(());
            }
            Group::RevealTrashHq(n) => {
                if g.selected.len() != usize::from(n) {
                    return Err("Insufficient cards in HQ");
                }
                let chosen = std::mem::take(&mut g.selected);
                for &uid in &chosen {
                    g.reveal_by_corp(g.piece(uid).ok_or("Missing card in HQ")?.id);
                    g.rez_card_payment(source, uid, crate::AdditionalRez::RevealTrash);
                }
                return g.trash_hq_group(chosen, crate::state::HqTrash::Revealed);
            }
            Group::ExchangeHand(_) => {
                g.exchange = std::mem::take(&mut g.selected);
                if g.exchange.is_empty() {
                    return Ok(());
                }
                return group(
                    g,
                    source,
                    Batch(Group::ExchangeArchives(g.exchange.len() as u16)),
                    None,
                );
            }
            Group::ExchangeArchives(_) => {
                if g.selected.len() != g.exchange.len() {
                    return Err("Incomplete exchange");
                }
                for uid in std::mem::take(&mut g.exchange) {
                    let mut p = g.take(uid)?;
                    g.record_occurrence(crate::Occurrence::DiscardedFromHand(crate::Source::from(
                        &p,
                    )));
                    g.rotate(&mut p);
                    p.faceup = false;
                    g.corp.discard.push(p);
                }
                for uid in std::mem::take(&mut g.selected) {
                    let p = g.take(uid)?;
                    g.give_to_hand(p, crate::Location::Discard);
                }
                return Ok(());
            }
            Group::ShuffleRig(_) => {
                let mut targets = std::mem::take(&mut g.selected);
                // Remove selected children first so their hosts cannot
                // cause them to be trashed instead of shuffled.
                targets.sort_by_cached_key(|&uid| {
                    let mut at = g.piece(uid);
                    let mut depth = 0;
                    while let Some(host) = at.and_then(|p| p.host) {
                        depth += 1;
                        at = g.piece(host);
                    }
                    std::cmp::Reverse(depth)
                });
                for uid in targets {
                    g.return_to_stack(uid, false)?;
                }
                g.shuffle(crate::Side::Runner);
                return Ok(());
            }
            Group::TrashExceptProgram(_) | Group::TrashInstalledKind { .. } => {
                for uid in std::mem::take(&mut g.selected) {
                    if g.installed().any(|p| p.uid == uid) {
                        g.trash_by(Corp, uid)?;
                    }
                }
                return Ok(());
            }
            Group::Advance { each, .. } => {
                for uid in std::mem::take(&mut g.selected) {
                    g.place_advancement(uid, each)?;
                }
                return Ok(());
            }
            Group::RecoverFromArchives(_) | Group::RecoverFacedown(_) => {
                for uid in std::mem::take(&mut g.selected) {
                    let p = g.take(uid)?;
                    g.give_to_hand(p, crate::Location::Discard);
                }
                return Ok(());
            }
        }
    }
    if matches!(
        effect,
        ShuffleFromHand(_) | ShuffleOneFromHq | ShuffleUpToFromHand(_)
    ) {
        let chosen = std::mem::take(&mut g.selected);
        return batches::shuffle_hand(g, chosen, effect != ShuffleOneFromHq);
    }
    let count = g.selected.len();
    let shuffle =
        matches!(effect, Recycle(_)) || (count > 0 && matches!(effect, RecycleIfChosen(_)));
    if matches!(effect, TrashFromHand | DiscardAny) {
        let chosen = std::mem::take(&mut g.selected);
        return g.trash_hq_group(chosen, crate::state::HqTrash::Private);
    }
    for uid in std::mem::take(&mut g.selected) {
        let mut p = g.take(uid)?;
        p.faceup = false;
        g.rotate(&mut p);
        if matches!(effect, TopFromArchives | BottomFromArchives { .. }) {
            g.record_occurrence(crate::Occurrence::DiscardToDeck(Corp));
        }
        if shuffle || effect == TopFromArchives {
            // A move to the deck puts the piece on top before shuffling.
            g.corp.deck.insert(0, p);
        } else if matches!(effect, BottomFromArchives { .. }) {
            g.corp.deck.push(p);
        } else {
            g.discard_card(p);
        }
    }
    if shuffle {
        g.shuffle_batch(Corp, crate::ShuffleBatch::Discard(count));
    }
    Ok(())
}

pub(crate) fn other_ice(g: &Game) -> impl Iterator<Item = &Piece> {
    g.servers
        .iter()
        .filter(|s| g.run.as_ref().is_some_and(|r| r.server != s.id))
        .flat_map(|s| &s.ice)
        .filter(|p| p.rezzed)
}

fn derez_targets(g: &Game, source: Uid) -> impl Iterator<Item = &Piece> {
    g.corp_targets()
        .filter(move |p| p.uid != source && p.rezzed)
}

fn alternate_trash_targets(g: &Game, side: crate::Side) -> impl Iterator<Item = &Piece> {
    g.installed_targets()
        .filter(move |p| p.id.card().side == side && !p.immune_to_trash())
}

fn advance_targets(g: &Game, source: Uid, effect: CorpEffect) -> impl Iterator<Item = &Piece> {
    g.corp_targets().filter(move |p| match effect {
        AdvanceIce(_) => p.id.card().kind == Kind::Ice,
        OptionalAdvance { .. } | OptionalPaidAdvance(_) => g.advanceable(p),
        MatchAdvancementOnOtherIce => p.uid != source && p.id.card().kind == Kind::Ice,
        _ => false,
    })
}

pub(crate) fn apply(
    g: &mut Game,
    source: Uid,
    answer: Option<Action>,
    effect: CorpEffect,
) -> Result<()> {
    match effect {
        Attach(_) | AttachAfterRez(_) | TrashHost(_) | TrashAndDerezHost | DerezCopy(_) => {
            return conditions::apply(g, source, answer, effect);
        }
        ForfeitCost => return forfeiture::pay(g, source, answer),
        AdvanceTimes { target, count } => {
            return forfeiture::advance(g, source, answer, target, count);
        }
        RemovePublicityForCredits(value) => {
            let n = value.clamp(0, i16::from(g.bad_pub));
            return g.effects(
                Corp,
                source,
                &[Effect::RemoveBadPublicity(n as u8), Effect::Gain(n)],
            );
        }
        ConcealArchives => {
            let mut discard = std::mem::take(&mut g.corp.discard);
            for card in &mut discard {
                card.faceup = false;
                card.runner_seen = false;
                g.rotate(card);
            }
            g.corp.discard = discard;
        }
        ShuffleArchives => {
            let pile = std::mem::take(&mut g.corp.discard);
            for mut p in pile {
                p.faceup = false;
                p.runner_seen = false;
                g.rotate(&mut p);
                g.corp.deck.insert(0, p);
            }
            g.shuffle(Corp);
        }
        ReplaceHeapTrash => {
            let eligible = std::mem::take(&mut g.runner_state.heap_targets);
            match answer {
                Some(Action::Answer(false)) => {}
                Some(Action::Select(uid)) if g.can_replace_heap() => {
                    let target = eligible
                        .into_iter()
                        .find(|target| target.uid == uid)
                        .ok_or("Invalid trash replacement")?;
                    g.replace_heap_destination(target)?;
                }
                _ => return Err("Invalid trash replacement"),
            }
        }
        Build(rule) => return build::resolve(g, source, rule, answer),
        ChooseFace => match answer {
            None => return g.ask(Corp, Corp, source, Effect::Corp(effect)),
            Some(Action::CorpChoice(orders::Choice::Amount(face))) => {
                g.secret_face = Some(face as u8)
            }
            _ => return Err("Expected a private face"),
        },
        RevealFace => {
            let face = g.secret_face.take().unwrap_or(1);
            let card = g.piece(source).ok_or("Missing multi-face identity")?;
            let (_, action) = definition(card.id)
                .and_then(|d| d.identity_faces.get(usize::from(face) - 1))
                .ok_or("Bad identity face")?;
            g.effects(Corp, source, &[Effect::SetFace(face), *action])?;
        }
        SpendDividend(_) | ResolveDividend(_) | ConfirmFreeInstall | FreeInstall => {
            return dividends::apply(g, source, answer, effect);
        }
        Orders(rule) => return orders::apply(g, source, answer, rule),
        SelectCards(rule) => return selection::apply(g, source, answer, rule),
        OptionalDerez | DerezToLockIceAbilities => {
            if answer.is_none() && derez_targets(g, source).next().is_some() {
                return g.ask(Corp, Corp, source, Effect::Corp(effect));
            }
            if let Some(Action::Select(uid)) = answer {
                if effect == DerezToLockIceAbilities {
                    let lock =
                        crate::Source::from(g.piece(source).ok_or("Missing restriction source")?);
                    g.resolve_derez(Corp, uid, Some(lock))?;
                    crate::runner::derezzed(g, uid, false)?;
                } else {
                    g.derez(uid)?;
                }
            }
        }
        SwapIce(first) => match answer {
            None if g.servers.iter().map(|s| s.ice.len()).sum::<usize>() >= 2 => {
                return g.ask(Corp, Corp, source, Effect::Corp(effect));
            }
            Some(Action::Select(next)) if first.is_none() => {
                return g.ask(Corp, Corp, source, Effect::Corp(SwapIce(Some(next))));
            }
            Some(Action::Select(next)) => {
                crate::runner::swap_ice(g, crate::Side::Corp, first.ok_or("Missing ice")?, next)?;
                return apply(g, source, None, SwapIce(None));
            }
            Some(Action::Answer(false)) if first.is_some() => {
                return apply(g, source, None, SwapIce(None));
            }
            _ => (),
        },
        AlternateTrash { side, reward, draw } => {
            if answer.is_none() && alternate_trash_targets(g, side).next().is_some() {
                return g.ask(side, Corp, source, Effect::Corp(effect));
            }
            if let Some(Action::Select(uid)) = answer {
                // Resolve all reactions to the paid trash before asking the other player.
                g.effects(
                    Corp,
                    source,
                    &[Effect::Corp(AlternateTrash {
                        side: side.other(),
                        reward,
                        draw,
                    })],
                )?;
                g.trash_installed(Some(side), uid)?;
            } else if side != Corp {
                g.effects(Corp, source, &[Effect::Gain(reward), Effect::Draw(draw)])?;
            }
        }
        ShuffleInstalledForSteal(count) => {
            let Some(Action::Select(uid)) = answer else {
                return Err("Select installed cards");
            };
            if g.selected.contains(&uid) || !g.rig.iter().any(|p| p.uid == uid) {
                return Err("Invalid installed card");
            }
            g.selected.push(uid);
            if g.selected.len() < usize::from(count) {
                return g.ask(crate::Side::Runner, Corp, source, Effect::Corp(effect));
            }
            let mut chosen = std::mem::take(&mut g.selected);
            let mut moves = Vec::with_capacity(chosen.len() + 1);
            // Uninstall children before hosts. Leaving play can trigger
            // other effects, so each move has its own resumable instruction.
            while !chosen.is_empty() {
                let i = chosen
                    .iter()
                    .position(|host| {
                        !g.rig
                            .iter()
                            .any(|p| p.host == Some(*host) && chosen.contains(&p.uid))
                    })
                    .ok_or("Invalid host cycle")?;
                moves.push(Effect::Corp(UninstallToStack(chosen.remove(i))));
            }
            moves.push(Effect::ShuffleDeck(crate::Side::Runner));
            g.effects(Corp, source, &moves)?;
        }
        UninstallToStack(uid) => {
            if g.rig.iter().any(|p| p.uid == uid) {
                g.return_to_stack(uid, false)?;
            }
        }
        BuildRemote { previous, left } => match answer {
            None if left > 0 && build_candidates(g, previous).next().is_some() => {
                return g.ask(Corp, Corp, source, Effect::Corp(effect));
            }
            Some(Action::Select(uid)) => {
                let site = building_site(g, previous)
                    .ok_or("Missing remote")?
                    .to_owned();
                if left > 1 {
                    g.effects(
                        Corp,
                        source,
                        &[Effect::Corp(BuildRemote {
                            previous: Some(uid),
                            left: left - 1,
                        })],
                    )?;
                }
                return g.install_corp(uid, site, 0);
            }
            _ => (),
        },
        Partition(mask) => {
            let split = partition(g, source).ok_or("Missing split instructions")?;
            match (mask, answer) {
                (None, None) => return g.ask(Corp, Corp, source, Effect::Corp(effect)),
                (None, Some(Action::CorpChoice(orders::Choice::Partition(m))))
                    if split.valid(m) =>
                {
                    return g.ask(
                        crate::Side::Runner,
                        Corp,
                        source,
                        Effect::Corp(Partition(Some(m))),
                    );
                }
                (Some(a), Some(Action::CorpChoice(orders::Choice::ChooseGroup(m))))
                    if split.valid(a) && (m == a || m == split.complement(a)) =>
                {
                    let selected: Vec<_> = split.group(m).map(|clause| clause.effect).collect();
                    return g.effects(Corp, source, &selected);
                }
                _ => return Err("Invalid group"),
            }
        }
        RunnerTrash(kind) => match answer {
            None if trash_targets(g, kind).next().is_some() => {
                return g.ask(crate::Side::Runner, Corp, source, Effect::Corp(effect));
            }
            Some(Action::Select(uid)) => return g.trash_by(crate::Side::Runner, uid),
            _ => (),
        },
        NextActions(count) => g.change_next_clicks(count)?,
        ExchangeStorage => match answer {
            None => {
                if let Some(p) = g.hosted.iter().find(|p| p.host == Some(source)) {
                    return g.collect_hidden(source, p.uid, Corp);
                }
                if !g.corp.hand.is_empty() {
                    return g.ask(Corp, Corp, source, Effect::Corp(effect));
                }
            }
            Some(Action::Select(uid)) => return g.host_hidden(source, uid),
            _ => return Err("Invalid host selection"),
        },
        SearchRezzed(uid) => match answer {
            None => return g.ask(Corp, Corp, source, Effect::Corp(effect)),
            Some(Action::Answer(true)) => {
                if let Some(id) = g.piece(uid).map(|p| p.id)
                    && g.corp.deck.iter().any(|p| p.id == id)
                {
                    return g.ask(Corp, Corp, source, Effect::Corp(FetchRezzed(id)));
                }
                g.shuffle(Corp);
            }
            _ => (),
        },
        FetchRezzed(_) => {
            if let Some(Action::Select(uid)) = answer {
                let copy = g.take(uid)?;
                let reveal = g.reveal_from_rd(copy.id);
                g.give_revealed_to_hand(copy, crate::Location::Deck, reveal);
            }
            g.shuffle(Corp);
        }
        CounterOnScored(uid) => {
            if g.corp.scored.iter().any(|p| p.uid == uid) {
                if answer.is_none() {
                    return g.ask(Corp, Corp, source, Effect::Corp(effect));
                }
                if answer == Some(Action::Answer(true)) {
                    g.change_agenda_counters(uid, Corp, 1)?;
                }
            }
        }
        PlayCurrent => {
            if answer.is_none() && currents(g).next().is_some() {
                return g.ask(Corp, Corp, source, Effect::Corp(effect));
            }
            if let Some(Action::Select(uid)) = answer {
                return g.play_operation(uid);
            }
        }
        RevealInHand => {
            let p = g
                .corp
                .hand
                .iter()
                .find(|p| p.uid == source)
                .ok_or("Missing revealed card")?;
            let (print, current) = (p.id, p.handle);
            g.reveal_by_corp(print);
            g.awaiting_cycle
                .retain(|&handle| g.corp.hand.iter().any(|q| q.handle == handle));
            g.awaiting_cycle.push(current);
        }
        ShuffleRevealedFor { credits, draw } => {
            if let Some(p) = g
                .corp
                .hand
                .iter()
                .find(|p| p.uid == source && g.awaiting_cycle.contains(&p.handle))
            {
                g.awaiting_cycle.retain(|&handle| handle != p.handle);
                let mut card = g.take(source)?;
                g.rotate(&mut card);
                g.corp.deck.insert(0, card);
                g.shuffle(Corp);
                g.effects(Corp, source, &[Effect::Gain(credits), Effect::Draw(draw)])?;
            }
        }
        InspectRd(n) => {
            g.look_at_top(Corp, Corp, n.into(), true);
        }
        ReturnToRd(kept) => {
            let n = usize::from(kept);
            let cards = g.corp.deck.get_mut(..n).ok_or("Missing R&D cards")?;
            // Returning cards gives them new identities even when the chosen order is unchanged.
            for card in cards.iter_mut().rev() {
                card.handle = g.next_handle;
                g.next_handle += 1;
            }
            if let Some(run) = &mut g.run {
                run.returned_to_rd(cards);
            }
        }
        TrashRdRange { offset, count } => {
            let start = usize::from(offset);
            let end = start + usize::from(count);
            let trash: Vec<_> = g
                .corp
                .deck
                .get(start..end)
                .ok_or("Missing R&D cards")?
                .iter()
                .map(|p| p.uid)
                .collect();
            for uid in trash {
                g.trash_private_card(uid)?;
            }
        }
        BottomStaged => {
            for uid in std::mem::take(&mut g.staged_archives) {
                let p = g.take(uid)?;
                g.place_in_deck(p, true);
            }
        }
        InstallIceAnywhere => match answer {
            None if installable_ice(g).next().is_some() => {
                return g.ask(Corp, Corp, source, Effect::Corp(effect));
            }
            Some(Action::Select(uid)) => return g.ask(Corp, Corp, uid, Effect::Corp(IcePosition)),
            _ => (),
        },
        IcePosition => match answer {
            Some(Action::CorpChoice(orders::Choice::IceSlot { server, position })) => {
                return g.install_inward(source, &server, position);
            }
            _ => return Err("Invalid ice position"),
        },
        OptionalTrashTopRd => match answer {
            None if !g.corp.deck.is_empty() => {
                g.disclose();
                return g.ask(Corp, Corp, source, Effect::Corp(effect));
            }
            Some(Action::Answer(true)) => {
                let uid = g.corp.deck.first().ok_or("Missing top card")?.uid;
                g.trash_installed(Some(Corp), uid)?;
            }
            _ => (),
        },
        PayOrTrashForEncounter { ice, price } => match answer {
            None => {
                let serial = g.serial;
                g.piece_mut(source).ok_or("Missing encounter source")?.used = Some(serial);
                if g.corp.credits >= price || !g.corp.hand.is_empty() {
                    return g.ask(Corp, Corp, source, Effect::Corp(effect));
                }
            }
            Some(Action::CorpChoice(orders::Choice::Pay(n))) if n == price => {
                g.pay(Corp, n)?;
                g.effects(Corp, source, &[Effect::Corp(EncounterPassed(ice))])?;
            }
            Some(Action::CorpChoice(orders::Choice::TrashFromHand)) => {
                return g.ask(Corp, Corp, source, Effect::Corp(TrashForEncounter(ice)));
            }
            Some(Action::CorpChoice(orders::Choice::Decline)) => (),
            _ => return Err("Missing encounter cost"),
        },
        TrashForEncounter(ice) => {
            let Some(Action::Select(uid)) = answer else {
                return Err("Choose a card to trash");
            };
            g.effects(Corp, source, &[Effect::Corp(EncounterPassed(ice))])?;
            g.trash_private_card(uid)?;
        }
        EncounterPassed(ice) => {
            if g.piece(ice).is_some_and(|p| p.rezzed) && g.run.is_some() {
                crate::run::encounter_ice(g, ice)?;
            }
        }
        TemporaryRez => match answer {
            None if g.temporary_rez_targets(source).next().is_some() => {
                return g.ask(Corp, Corp, source, Effect::Corp(effect));
            }
            Some(Action::Select(uid)) => return g.temporary_rez(source, uid),
            _ => (),
        },
        LeaseAttackedIce(count) => match answer {
            None if g.run.is_some() && g.piece(source).is_some_and(|p| p.agenda > 0) => {
                return g.ask(Corp, Corp, source, Effect::Corp(effect));
            }
            Some(Action::Answer(true)) => return g.lease_ice(source, count),
            _ => (),
        },
        RezAttackedIce(count) | DerezScheduledIce(count) => {
            return g.choose_temporary_ice(source, effect, count, answer);
        }
        GrantHqSelection => {
            if let Some(run) = &mut g.run {
                run.hq_selector = Some(source);
            }
        }
        ChooseHqAccess => match answer {
            Some(Action::Select(uid)) => return crate::run::select_hq(g, uid),
            _ => return Err("Select a card from HQ"),
        },
        DiscountedSubtypeRez => match answer {
            None if discounted_rezzes(g).next().is_some() => {
                return g.ask(Corp, Corp, source, Effect::Corp(effect));
            }
            Some(Action::Select(uid)) => {
                let (_, fee) = discounted_rezzes(g)
                    .find(|&(id, _)| id == uid)
                    .ok_or("Invalid rez target")?;
                return g.begin_rez(uid, fee);
            }
            _ => (),
        },
        NameType => match answer {
            None => return g.ask(Corp, Corp, source, Effect::Corp(effect)),
            Some(Action::CorpChoice(orders::Choice::Type(kind))) => g.chosen_type = Some(kind),
            Some(Action::CorpChoice(orders::Choice::Decline)) => (),
            _ => return Err("Choose a card type"),
        },
        InstallAtSubject(origin) => match answer {
            None => {
                let mut choices = Vec::new();
                options(g, source, effect, &mut choices);
                if choices.len() > 1 {
                    return g.ask(Corp, Corp, source, Effect::Corp(effect));
                }
            }
            Some(Action::Select(uid)) => {
                let site = subject_server(g, origin)
                    .ok_or("Missing installation server")?
                    .to_owned();
                return orders::install::install_at(g, source, uid, site, None);
            }
            _ => (),
        },
        OfferExposure {
            target,
            price,
            prevent,
        } => {
            if subject_server(g, target).is_none() {
                return Ok(());
            }
            if answer.is_none() {
                return g.ask(
                    if prevent { Corp } else { crate::Side::Runner },
                    crate::Side::Runner,
                    source,
                    Effect::Corp(effect),
                );
            }
            if prevent {
                if matches!(answer, Some(Action::Answer(true))) {
                    g.pay(Corp, price)?;
                } else {
                    g.expose(target)?;
                }
            } else if matches!(answer, Some(Action::Answer(true))) {
                if g.corp.credits >= price {
                    return g.ask(
                        Corp,
                        crate::Side::Runner,
                        source,
                        Effect::Corp(OfferExposure {
                            target,
                            price,
                            prevent: true,
                        }),
                    );
                }
                g.expose(target)?;
            }
        }
        PayToBottomGrip { draw } => match answer {
            None => return g.ask(Corp, Corp, source, Effect::Corp(effect)),
            Some(Action::Answer(false)) => (),
            Some(Action::CorpChoice(orders::Choice::Amount(n))) => {
                g.pay(Corp, n)?;
                let count = (n as usize).min(g.runner.hand.len());
                g.return_random_grip(u8::try_from(count).map_err(|_| "Grip too large")?)?;
                g.draw(crate::Side::Runner, usize::from(draw))?;
            }
            _ => return Err("Choose a payment"),
        },
        ForfeitToRecover { agenda, gain } => {
            if g.score_owner(source) != Some(Corp)
                || g.score_owner(agenda) != Some(crate::Side::Runner)
            {
                return Ok(());
            }
            if answer.is_none() {
                return g.ask(Corp, Corp, source, Effect::Corp(effect));
            }
            if matches!(answer, Some(Action::Answer(true))) {
                g.effects(
                    Corp,
                    source,
                    &[Effect::Corp(RecoverStolen(agenda)), Effect::Gain(gain)],
                )?;
                return g.forfeit(source);
            }
        }
        RecoverStolen(uid) => {
            if g.score_owner(uid) == Some(crate::Side::Runner) {
                let p = g.take_scored(crate::Side::Runner, uid)?;
                let before = crate::Source::from(&p);
                g.returned_card(p, before, true, true);
            }
        }
        DenyRunWithRez { selected } => {
            if selected.is_none() && answer.is_none() {
                return g.ask(Corp, crate::Side::Runner, source, Effect::Corp(effect));
            }
            if let Some(Action::Select(uid)) = answer {
                let cost = g
                    .piece(uid)
                    .and_then(|p| g.discounted_rez_cost(p, 0))
                    .ok_or("Ice cannot rez")?;
                g.effects(
                    crate::Side::Runner,
                    source,
                    &[Effect::Corp(DenyRunWithRez {
                        selected: Some(uid),
                    })],
                )?;
                return g.begin_rez(uid, cost);
            }
            let index = g
                .chosen_servers
                .iter()
                .position(|x| x.0 == source)
                .ok_or("Missing server choice")?;
            let (_, server) = g.chosen_servers.remove(index);
            if selected.is_none_or(|uid| g.piece(uid).is_none_or(|p| !p.rezzed))
                && crate::runner::targets(g, trace7_cards::Target::Any).any(|site| site == server)
            {
                return crate::run::start(
                    g,
                    &server,
                    Some(source),
                    trace7_cards::Run {
                        ice_rez_limit: Some(0),
                        ..trace7_cards::Run::ANY
                    },
                );
            }
        }
        ChooseRunToDeny | ChooseServer { .. } | RedirectEncounter => match answer {
            None if effect == ChooseRunToDeny => {
                return g.ask(
                    crate::Side::Runner,
                    crate::Side::Runner,
                    source,
                    Effect::Corp(effect),
                );
            }
            None => return g.ask(Corp, Corp, source, Effect::Corp(effect)),
            Some(Action::Runner(crate::runner::Choice::Assign(Some(site)))) => {
                if effect == RedirectEncounter {
                    return crate::run::redirect_encounter(g, &site);
                }
                if let ChooseServer { focus } = effect {
                    g.record_reminder(crate::Occurrence::SelectedServer {
                        server: site.clone(),
                        focus,
                    });
                }
                g.chosen_servers.retain(|(uid, _)| *uid != source);
                g.chosen_servers.push((source, site));
                if effect == ChooseRunToDeny {
                    return apply(g, source, None, DenyRunWithRez { selected: None });
                }
            }
            _ => return Err("Select a server"),
        },
        TrashApproachedIce => {
            let ice = g
                .run
                .as_ref()
                .and_then(|r| r.ice)
                .ok_or("Missing approached ice")?;
            g.trash_corp_cost(ice)?;
        }
        RedirectArchives => crate::run::redirect_outside(g, "archives")?,
        MoveAdvancement(from) => match answer {
            None => return g.ask(Corp, Corp, source, Effect::Corp(effect)),
            Some(Action::Select(uid)) => {
                if let Some(origin) = from {
                    g.move_advancement(origin, uid, 1)?;
                } else {
                    return g.ask(Corp, Corp, source, Effect::Corp(MoveAdvancement(Some(uid))));
                }
            }
            _ => (),
        },
        DerezOtherIceForCredits(n) => {
            if answer.is_none() && other_ice(g).next().is_some() {
                return g.ask(Corp, Corp, source, Effect::Corp(effect));
            }
            if let Some(Action::Select(uid)) = answer {
                g.piece_mut(source).ok_or("Missing scored card")?.used = Some(g.serial);
                g.effects(Corp, source, &[Effect::Gain(n)])?;
                g.derez(uid)?;
            }
        }
        LoseRunnerCredits(n) => {
            g.lose_to_corp(n);
        }
        OptionalTagForCredits {
            minimum,
            credits,
            tags,
        } => {
            if answer.is_none()
                && g.runner.points.max(g.corp.points) >= i16::from(minimum)
                && g.corp.credits >= credits
            {
                return g.ask(Corp, Corp, source, Effect::Corp(effect));
            }
            if matches!(answer, Some(Action::Answer(true))) {
                g.after_corp_payment(credits, crate::PaymentReason::GiveTags(tags), |g| {
                    g.tag_from(source, tags.into())
                })?;
            }
        }
        EndRun => crate::run::end_from_card(g, source)?,
        PreventSteal => g.prevent_access_steal(source)?,
        PreventSuccess => {
            let suppressor = g
                .queue
                .origin()
                .zip(g.queue.current_parent())
                .map(|(origin, id)| crate::EventRef { origin, id });
            let run = g.run.as_mut().ok_or("Missing run")?;
            run.prevent_success = true;
            run.suppressor = suppressor;
        }
        Purge => g.purge()?,
        ChangePower(amount) | LoadPower(amount) => {
            let p = g.piece_mut(source).ok_or("Missing hosted counter source")?;
            let previous = p.power;
            if amount < 0 {
                p.empty.power |= p.power > 0;
            }
            p.power = p
                .power
                .checked_add(amount)
                .ok_or("Power counter limit")?
                .max(0);
            let remaining = p.power;
            let card = crate::Source::from(&*p);
            let change = g.record_counter_for(
                card,
                crate::CounterKind::Power,
                remaining - previous,
                remaining,
                matches!(effect, LoadPower(_)).then_some(crate::CounterPurpose::Load),
            );
            if source == g.corp.identity.uid && g.has_winning_score(Corp) {
                g.counter_win(Corp, change);
            }
        }
        AdvanceIce(_)
        | OptionalAdvance { .. }
        | OptionalPaidAdvance(_)
        | MatchAdvancementOnOtherIce => {
            let count = match effect {
                AdvanceIce(n) => i16::from(n),
                MatchAdvancementOnOtherIce => {
                    g.advancement(g.piece(source).ok_or("Missing advancement source")?)
                }
                OptionalPaidAdvance(price) if g.corp.credits < price => return Ok(()),
                OptionalAdvance { minimum }
                    if g.piece(source).is_some_and(|p| p.advancement < minimum) =>
                {
                    return Ok(());
                }
                _ => 1,
            };
            if answer.is_none() && advance_targets(g, source, effect).next().is_some() {
                return g.ask(Corp, Corp, source, Effect::Corp(effect));
            }
            if let Some(Action::Select(uid)) = answer {
                if let OptionalPaidAdvance(price) = effect {
                    g.pay_for_placement(uid, price, count)?;
                } else {
                    g.place_advancement(uid, count)?;
                }
            }
        }
        RepeatScore { .. } => {
            if answer.is_none() && score_abilities(g, source).next().is_some() {
                return g.ask(Corp, Corp, source, Effect::Corp(effect));
            }
            if let Some(Action::Select(uid)) = answer {
                // Only this ability resolves. No new score or points event.
                g.trigger(uid, Event::Scored)?;
            }
        }
        OptionalAgendaCounter => {
            if answer.is_none() && targets(g, source, effect).next().is_some() {
                return g.ask(Corp, Corp, source, Effect::Corp(effect));
            }
            if let Some(Action::Select(uid)) = answer {
                g.change_agenda_counters(uid, Corp, 1)?;
            }
        }
        TrashFromHand
        | Batch(_)
        | Forfeit { .. }
        | DiscardAny
        | Recycle(_)
        | ShuffleOneFromHq
        | ShuffleFromHand(_)
        | ShuffleUpToFromHand(_)
        | RecycleIfChosen(_)
        | ReturnToGrip(_)
        | TrashResources { .. }
        | TrashPrograms(_)
        | TrashRig { .. }
        | BottomFromArchives { .. }
        | TopFromArchives
        | ToHq(Search::Copies { .. } | Search::Many { .. } | Search::UpTo(_) | Search::Sysops(_)) =>
        {
            return group(g, source, effect, answer);
        }
        TrashResourceOrLose(rate) => {
            let count = targets(g, source, effect).count();
            if answer.is_none() && count > 0 {
                return g.ask(crate::Side::Runner, Corp, source, Effect::Corp(effect));
            }
            if let Some(Action::Select(uid)) = answer {
                g.trash_as_cost(uid)?;
                if !g.rig.iter().any(|p| p.uid == uid) {
                    return Ok(());
                }
            }
            let n = i16::try_from(count).map_err(|_| "Resource limit")?;
            g.lose_credits(crate::Side::Runner, rate.saturating_mul(n));
        }
        ToHq(Search::Product) => {
            if let Some(Action::Select(uid)) = answer {
                let print = g.piece(uid).ok_or("Missing search selection")?.id;
                let search = Search::Copies {
                    print,
                    first: Some(uid),
                };
                return apply(g, source, None, ToHq(search));
            }
            if answer.is_none() && targets(g, source, effect).next().is_some() {
                return g.ask(Corp, Corp, source, Effect::Corp(effect));
            }
            g.shuffle(Corp);
        }
        OptionalSearchNonAgenda if answer.is_none() => {
            return g.ask(Corp, Corp, source, Effect::Corp(effect));
        }
        OptionalSearchNonAgenda if matches!(answer, Some(Action::Answer(true))) => {
            return apply(g, source, None, RevealNonAgenda);
        }
        OptionalTrashResource
        | OptionalTrashTrojan
        | OptionalRecover
        | RevealNonAgenda
        | ToHq(_) => {
            if answer.is_none()
                && targets(g, source, effect).any(|p| {
                    effect != ToHq(Search::RevealMatchingArchives) || recovery_target(g, source, p)
                })
            {
                return g.ask(Corp, Corp, source, Effect::Corp(effect));
            }
            let choice = if let Some(Action::Select(uid)) = answer {
                Some(uid)
            } else {
                None
            };
            if matches!(effect, OptionalTrashResource | OptionalTrashTrojan) {
                if let Some(uid) = choice {
                    g.trash_by(Corp, uid)?;
                }
            } else {
                let card = choice.map(|uid| g.take(uid)).transpose()?;
                to_hq(g, effect, card.into_iter().collect());
            }
        }
        OptionalSearchNonAgenda => {}
    }
    Ok(())
}

#[cfg(test)]
mod tests;
