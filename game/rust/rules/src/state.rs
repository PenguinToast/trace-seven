use super::*;
use std::sync::Arc;
use trace7_cards::behavior::{Damage, DamageReport};

mod legacy;
pub use legacy::RecoveryStop;
mod trash;
pub use trash::TrashDestination;
use trash::TrashOutcome;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
enum TrashCause {
    GripBatch { removed: bool },
    PreventDraw,
    Direct,
    Access,
    InstallReplacement,
    Subroutine(Uid),
    Cost,
    TrashAbility,
    HostLost,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
struct Trash {
    actor: Option<Side>,
    reveal: bool,
    cause: TrashCause,
}

#[derive(Clone, Copy)]
pub(crate) enum HqTrash {
    Private,
    Revealed,
    Cost,
    Random(Side),
}

#[derive(Default)]
struct ReactionGroup {
    hq_loss: bool,
    corp: Vec<crate::triggers::CorpInstruction>,
    runner: Vec<runner::Trigger>,
    /// A local observer that sees its own removal still sees the other
    /// qualifying cards leaving in this simultaneous instruction (CR 9.1.8g).
    retained: Vec<crate::triggers::BatchObserver>,
}

impl ReactionGroup {
    fn queue(self, game: &mut Game, event: Event) -> Result<()> {
        game.queue_reaction_window(event, None, self.corp, self.runner)
    }
}

impl Game {
    /// One order decision per side for the entire simultaneous batch.
    /// Stack the active player's instructions last so they resolve first.
    pub(crate) fn queue_reaction_window(
        &mut self,
        event: Event,
        subject: Option<Uid>,
        corp: Vec<crate::triggers::CorpInstruction>,
        runner: Vec<runner::Trigger>,
    ) -> Result<()> {
        // Removing cards can also invalidate hosts, even with no explicit
        // Runner observers. A draw without observers needs no such check.
        let notify_runner = !runner.is_empty() || event == Event::CorpCardTrashedByRunner;
        self.simultaneous(
            |g| {
                g.queue_instructions(event, subject, corp);
                Ok(())
            },
            |g| {
                if notify_runner {
                    runner::queue_observers(g, runner)
                } else {
                    Ok(())
                }
            },
        )
    }
}

/// Printed action cost before any discount from the current board.
pub fn printed_play_clicks(id: PrintId) -> u8 {
    let c = id.card();
    if !matches!(c.kind, Kind::Event | Kind::Operation) {
        1
    } else if c.has_subtype("double") {
        2
    } else if c.has_subtype("triple") {
        3
    } else {
        1 + definition(id).map_or(0, |d| d.extra_play_clicks)
    }
}

pub(crate) fn event_clicks(id: PrintId, double_discount: impl FnOnce() -> bool) -> u8 {
    if id.card().has_subtype("double") && double_discount() {
        1
    } else {
        printed_play_clicks(id)
    }
}

impl Game {
    /// One simultaneous window for all the accounts used to pay a cost.
    /// Queue the Corp order as well, so it cannot interrupt the active
    /// Runner's choices when several upgrades observe the same payment.
    pub(crate) fn queue_outside_spend(
        &mut self,
        receipt: Option<EventRef>,
        runner: Vec<runner::Trigger>,
    ) -> Result<()> {
        let event = Event::OutsideSpent;
        let mut group = ReactionGroup {
            runner,
            ..Default::default()
        };
        if self.active_run().is_some() {
            group.corp.extend(
                self.attacked_root_observers(event)
                    .map(|p| crate::triggers::CorpInstruction::new(p.uid, event)),
            );
        }
        self.during_event(receipt, |g| {
            if let Some(effects::Task::CostObservers(batch)) = g.queue.last_mut() {
                // Keep the collector on top until every component is paid.
                // The checkpoint orders both sides once the group closes.
                batch.collect(group.runner);
                if batch.outside_spend() && !group.corp.is_empty() {
                    return g.corp_cost_reactions(event, receipt, group.corp);
                }
                Ok(())
            } else {
                group.queue(g, event)
            }
        })
    }

    /// The source and both players observe the same tag gain. Capture the
    /// qualifying instructions together before either side can change the board.
    pub(crate) fn queue_tag_reactions(
        &mut self,
        receipt: Option<EventRef>,
        source: Option<Uid>,
        was_untagged: bool,
        first: bool,
    ) -> Result<()> {
        use crate::triggers::CorpInstruction;

        let mut group = ReactionGroup::default();
        let event = Event::RunnerTagged;
        if first && self.matches_trigger(&self.corp.identity, Event::FirstTag) {
            group.corp.push(CorpInstruction::new(
                self.corp.identity.uid,
                Event::FirstTag,
            ));
        }
        group.corp.extend(
            self.rezzed_root_observers(event)
                .map(|p| CorpInstruction::new(p.uid, event)),
        );
        let events = [Some(event), was_untagged.then_some(Event::TaggedFromZero)];
        runner::collect_observers(self, &events, receipt, &mut group.runner);
        if let Some(p) = source.and_then(|uid| self.piece(uid))
            && self.matches_trigger(p, Event::OwnTagApplied)
        {
            match p.id.card().side {
                Side::Corp => group
                    .corp
                    .push(CorpInstruction::new(p.uid, Event::OwnTagApplied)),
                Side::Runner => {
                    group
                        .runner
                        .extend(runner::Trigger::new(self, p, Event::OwnTagApplied, None))
                }
            }
        }
        for trigger in &mut group.runner {
            *trigger = trigger.in_window(event);
        }
        self.during_event(receipt, |g| group.queue(g, event))
    }
}

impl Piece {
    pub fn hosts_bad_publicity(&self) -> bool {
        self.publicity != 0
            && definition(self.id)
                .is_some_and(|d| d.modifiers.contains(&cards::Modifier::HostsBadPublicity))
    }

    /// Distinguish a depleted reserve from a counter the card never had.
    pub fn counter(&self, kind: CounterKind) -> Option<i16> {
        use CounterKind::*;
        let (amount, empty) = match kind {
            Advancement => (self.advancement, self.empty.advancement),
            Agenda => (self.agenda, self.empty.agenda),
            BadPublicity => (self.publicity, self.empty.publicity),
            Credits => (self.credits, self.credit_spent > 0 || self.empty.credits),
            Power => (self.power, self.empty.power),
            Virus => (self.virus, self.empty.virus),
        };
        (amount != 0 || empty).then_some(amount)
    }

    pub(crate) fn fixed_installation(&self) -> bool {
        self.rezzed
            && definition(self.id).is_some_and(|d| {
                d.modifiers
                    .contains(&trace7_cards::Modifier::FixedInstallation)
            })
    }

    pub(crate) fn immune_to_trash(&self) -> bool {
        self.rezzed
            && definition(self.id)
                .is_some_and(|d| d.modifiers.contains(&trace7_cards::Modifier::ImmuneToTrash))
    }

    pub(crate) fn issued(uid: Uid, id: PrintId) -> Self {
        Piece {
            uid,
            created: false,
            id,
            handle: u64::from(uid),
            score_value: None,
            hosted_points: 0,
            condition: false,
            host: None,
            runner_seen: false,
            face: 0,
            faceup: id.card().kind == Kind::Identity,
            rezzed: false,
            advancement: 0,
            scored_advancement: 0,
            scored_excess: 0,
            scored_turn: None,
            empty: EmptyCounters::default(),
            credit_spent: 0,
            agenda: 0,
            publicity: 0,
            credits: 0,
            power: 0,
            virus: 0,
            installed: 0,
            incarnation: 0,
            advanced: 0,
            used: None,
            first_advanced: None,
        }
    }

    /// Default face on installation, before optional disclosures or rez.
    pub fn installs_faceup(&self) -> bool {
        self.id.card().side == Side::Runner
            || definition(self.id)
                .is_some_and(|d| d.modifiers.contains(&cards::Modifier::InstallFaceup))
    }

    pub(crate) fn spend_hosted_credits(&mut self, n: i16) -> Result<()> {
        if n < 0 || n > self.credits {
            return Err("Insufficient hosted credits");
        }
        self.credits -= n;
        if n > 0 {
            self.credit_spent = self.credit_spent.saturating_add(n);
        }
        Ok(())
    }

    pub(crate) fn spend_power(&mut self, count: u8) -> Result<()> {
        if self.power < i16::from(count) {
            return Err("Insufficient power counters");
        }
        self.power -= i16::from(count);
        if count > 0 {
            self.empty.power = self.power == 0;
        }
        Ok(())
    }

    pub(crate) fn spend_advancement(&mut self, count: i16) -> Result<()> {
        if count < 0 || self.advancement < count {
            return Err("Insufficient advancement counters");
        }
        self.advancement -= count;
        self.empty.advancement = self.advancement == 0;
        Ok(())
    }

    pub(crate) fn clear_advancement(&mut self) {
        self.advancement = 0;
        self.empty.advancement = false;
    }
}

impl Player {
    fn registered(side: Side, deck: Deck, next: &mut u32, min_size: usize) -> Result<Self> {
        if deck.identity.card().side != side
            || deck.identity.card().kind != Kind::Identity
            || deck.copies.len() > 1024
            || deck.copies.len() < min_size
            || deck
                .copies
                .iter()
                .any(|id| id.card().side != side || id.card().kind == Kind::Identity)
        {
            return Err("Invalid registration");
        }
        if std::iter::once(&deck.identity)
            .chain(&deck.copies)
            .any(|&id| definition(id).is_none())
        {
            return Err("Missing card definition");
        }
        let mut issue = |id: PrintId| {
            let uid = *next;
            *next += 1;
            Piece::issued(uid, id)
        };
        let mut ids = deck.copies;
        ids.sort_unstable_by_key(|id| id.name());
        Ok(Self {
            identity: issue(deck.identity),
            deck: ids.into_iter().map(issue).collect(),
            hand: Vec::new(),
            discard: Vec::new(),
            resolving: Vec::new(),
            scored: Vec::new(),
            removed: Vec::new(),
            credits: 5,
            clicks: 0,
            start_loss: 0,
            tags: 0,
            points: 0,
            core: 0,
        })
    }

    fn pieces(&self) -> impl Iterator<Item = &Piece> {
        std::iter::once(&self.identity)
            .chain(&self.resolving)
            .chain(&self.hand)
            .chain(&self.deck)
            .chain(&self.discard)
            .chain(&self.scored)
            .chain(&self.removed)
    }
    fn pieces_mut(&mut self) -> impl Iterator<Item = &mut Piece> {
        std::iter::once(&mut self.identity)
            .chain(&mut self.resolving)
            .chain(&mut self.hand)
            .chain(&mut self.deck)
            .chain(&mut self.discard)
            .chain(&mut self.scored)
            .chain(&mut self.removed)
    }
}
impl Server {
    pub fn new(id: String) -> Self {
        Self {
            id,
            root: Vec::new(),
            ice: Vec::new(),
        }
    }

    /// Hosted installations share the server's storage and can have active
    /// abilities, but only the top-level cards occupy its root.
    pub(crate) fn root_cards(&self) -> impl Iterator<Item = &Piece> {
        self.root.iter().filter(|p| p.host.is_none())
    }
}

enum IceSlot {
    Vacated,
    Replaced,
}

enum ClickPayment {
    Action,
    Replay,
    Encounter,
    Run(Vec<(crate::Source, u8)>),
}

impl Game {
    /// Record discard entry separately from trash. Discards and resolving
    /// operations can enter Archives without a trash event. A later move
    /// out of Archives must not erase the observation for this turn.
    pub(crate) fn discard_card(&mut self, p: Piece) {
        self.discard_from(p, false);
    }

    fn discard_from(&mut self, p: Piece, tracked: bool) {
        if p.created {
            self.player_mut(p.id.card().side).removed.push(p);
            return;
        }
        if let Some(raid) = &mut self.heist {
            raid.moved(p.uid, (tracked || p.faceup).then(|| p.id.card().kind));
        }
        let side = p.id.card().side;
        self.added_archives |= side == Side::Corp;
        self.player_mut(side).discard.push(p);
    }

    /// The basic click and any additional clicks for an event or operation.
    pub(crate) fn play_tax(&self) -> i16 {
        self.play_taxes().map(|(_, n)| n).sum()
    }

    pub fn play_taxes(&self) -> impl Iterator<Item = (crate::PrintId, i16)> + '_ {
        self.play_tax_sources().map(|(source, n)| (source.id, n))
    }

    pub(crate) fn play_tax_sources(&self) -> impl Iterator<Item = (&Piece, i16)> + '_ {
        runner::active(self)
            .chain(self.current(Side::Corp))
            .filter(|p| !self.suppressed(p.uid))
            .flat_map(|p| {
                self.ability_text(p)
                    .into_iter()
                    .flat_map(|d| d.modifiers)
                    .filter_map(move |m| match *m {
                        cards::Modifier::PlayTax(n) => Some((p, n)),
                        _ => None,
                    })
            })
    }

    pub fn operation_cost(&self, id: PrintId) -> i16 {
        (id.card().cost.unwrap_or_default() + self.play_tax()).max(0)
    }

    pub(crate) fn double_event_discount(&self) -> bool {
        runner::bonuses(self).any(|m| m == cards::Modifier::DoubleEventDiscount)
    }

    pub fn play_clicks(&self, id: PrintId) -> u8 {
        let c = id.card();
        if c.kind == Kind::Event {
            return event_clicks(id, || self.double_event_discount());
        }
        if c.kind == Kind::Operation
            && c.has_subtype("double")
            && self.played_double != Some(self.serial)
            && self.servers.iter().flat_map(|s| &s.root).any(|p| {
                p.rezzed
                    && !self.suppressed(p.uid)
                    && definition(p.id).is_some_and(|d| {
                        d.modifiers.contains(&cards::Modifier::FirstDoubleDiscount)
                    })
            })
        {
            return 1;
        }
        printed_play_clicks(id)
    }
    /// Printed play restrictions apply before payment on either side.
    pub(crate) fn can_play(&self, id: PrintId) -> bool {
        self.can_play_with_clicks(id, self.play_clicks(id))
    }

    /// A play granted by a card effect charges additional clicks only.
    pub(crate) fn can_play_with_clicks(&self, id: PrintId, clicks: u8) -> bool {
        self.can_play_from(id, None, clicks, false)
    }

    pub(crate) fn can_play_with_costs(
        &self,
        card: &Piece,
        clicks: u8,
        waive_additional: bool,
    ) -> bool {
        self.can_play_from(card.id, Some(card.uid), clicks, waive_additional)
    }

    /// Waiving additional costs leaves printed play restrictions and
    /// opposing effects in force, even for plays from the heap or stack.
    fn can_play_from(
        &self,
        id: PrintId,
        incoming: Option<Uid>,
        clicks: u8,
        waive_additional: bool,
    ) -> bool {
        self.player(id.card().side).clicks >= clicks
            && definition(id)
                .is_some_and(|d| self.play_block(id, d, incoming, waive_additional).is_none())
    }

    pub fn installed_hardware_or_programs(&self) -> impl Iterator<Item = &Piece> {
        self.rig
            .iter()
            .filter(|p| p.faceup && matches!(p.id.card().kind, Kind::Hardware | Kind::Program))
    }

    pub(crate) fn all_centrals(&self) -> bool {
        self.successful.all_centrals()
    }

    pub fn new(seed: &str, decks: [Deck; 2]) -> Result<Self> {
        Self::inventory(seed, decks, 5)?.deal_opening(None)
    }

    /// A live game needs the actual setup journal for its opening revision.
    /// Simulations and card previews can skip recording entirely.
    pub fn recorded_deal(
        seed: &str,
        decks: [Deck; 2],
        scenario: Option<(mission::Mission, setup::Setup)>,
    ) -> Result<Self> {
        let scenario = scenario.map(|(mission, placement)| setup::Scenario {
            mission: Some(mission),
            placement,
        });
        Self::recorded_deal_at(seed, decks, scenario, trace7_catalog::CURRENT_CARD_POOL)
    }

    /// A transferred deal uses the original public catalog before any
    /// setup rule runs. The catalog does not select a gameplay version.
    pub fn recorded_deal_at(
        seed: &str,
        decks: [Deck; 2],
        scenario: Option<setup::Scenario>,
        version: u8,
    ) -> Result<Self> {
        let mut game = Self::inventory(seed, decks, 5)?;
        game.pool_version = version;
        game.start_recording(scenario)
    }

    pub fn room_deal(seed: &str, decks: [Deck; 2]) -> Result<Self> {
        Self::room_deal_at(seed, decks, trace7_catalog::CURRENT_CARD_POOL)
    }

    /// A verified room opening uses its original public choices from the very first deal.
    pub fn room_deal_at(seed: &str, decks: [Deck; 2], version: u8) -> Result<Self> {
        let mut game = Self::inventory(seed, decks, 5)?;
        game.pool_version = version;
        game.announced = true;
        game.start_recording(None)
    }

    pub fn pool_scope(&self) -> std::result::Result<trace7_catalog::Scope, String> {
        let [corp, runner] = &self.formats;
        if self.announced {
            trace7_catalog::Scope::room(self.pool_version, corp, runner)
        } else {
            trace7_catalog::Scope::solo(self.pool_version, corp, runner)
        }
    }

    fn start_recording(self, scenario: Option<setup::Scenario>) -> Result<Self> {
        let mut g = self;
        g.pool_scope().map_err(|_| "Invalid public card pool")?;
        g.begin_recording();
        g.start_rule(Rule::Setup);
        g.deal_opening(scenario)
    }

    fn deal_opening(mut self, scenario: Option<setup::Scenario>) -> Result<Self> {
        let g = &mut self;
        if let Some(scenario) = scenario {
            g.mission = scenario.mission;
            scenario.placement.enqueue(g);
        } else {
            g.queue
                .push(crate::effects::Task::OpeningDeck(Side::Runner));
            g.queue.push(crate::effects::Task::OpeningDeck(Side::Corp));
        }
        g.settle()?;
        Ok(self)
    }

    /// Issue stable physical copies before drawing, shuffling or placing any.
    pub(crate) fn inventory(
        seed: &str,
        [corp, runner]: [Deck; 2],
        min_size: usize,
    ) -> Result<Self> {
        let formats = [corp.format.clone(), runner.format.clone()];
        let goal = if formats.iter().all(|s| s == "starter") {
            6
        } else {
            7
        };
        let mut next = 0;
        Ok(Self {
            activity: None,
            heist: None,
            operation_played: false,
            operation_window: false,
            power_boosts: Vec::new(),
            revealed_access: None,
            distinct_action_from: None,
            secret_server: None,
            secret_face: None,
            repeat_spend: Vec::new(),
            repeats: corp
                .copies
                .iter()
                .chain(std::iter::once(&corp.identity))
                .any(|id| {
                    cards::effects(*id, Event::CorpAction).next().is_some()
                        || definition(*id).is_some_and(|d| {
                            d.modifiers
                                .iter()
                                .any(|m| matches!(m, cards::Modifier::RepeatActionRefund { .. }))
                        })
                })
                .then(Vec::new),
            installed_hq: false,
            installed_roots: Vec::new(),
            advanced_roots: Vec::new(),
            removed_tag: false,
            agenda_op_credit: false,
            corp_income: false,
            observed: Default::default(),
            installed_ice: false,
            added_archives: false,
            blocked_breaks: Vec::new(),
            corp: Player::registered(Side::Corp, corp, &mut next, min_size)?,
            runner: Player::registered(Side::Runner, runner, &mut next, min_size)?,
            formats,
            announced: false,
            goal,
            mission: None,
            objective: None,
            rig: Vec::new(),
            hosted: Vec::new(),
            servers: ["hq", "rd", "archives"]
                .into_iter()
                .map(|s| Server::new(s.into()))
                .collect(),
            next_remote: 1,
            serial: 0,
            turn: 0,
            side: Side::Corp,
            active: Side::Corp,
            phase: Phase::Mulligan,
            replacement: None,
            runner_pending: None,
            runner_state: Default::default(),
            protected_titles: Vec::new(),
            chosen_servers: Vec::new(),
            prefix_order: Vec::new(),
            rez_marks: Vec::new(),
            ice_types: Vec::new(),
            staged_archives: Vec::new(),
            named_cards: Vec::new(),
            chosen_type: None,
            deferred_derezzes: Vec::new(),
            score_locks: Vec::new(),
            manual_windows: [false; 2],
            run_timing: None,
            manual_funding: [false; 2],
            funding: None,
            prevention: None,
            run: None,
            winner: None,
            reason: None,
            outcome: None,
            crossings: [None, None],
            bad_pub: 0,
            current: None,
            drew_corp: false,
            runner_point_tax: None,
            draw_batch: None,
            draw_replacements: Vec::new(),
            played_double: None,
            played_mandate: None,
            play_rewards: Vec::new(),
            scored_points: 0,
            received_tag: false,
            next_clicks: 0,
            printed_ice_locks: Vec::new(),
            advance_blocked: false,
            skip_discard: false,
            ran: Default::default(),
            run_clock: Some(Default::default()),
            breached: Vec::new(),
            successful: Default::default(),
            successful_last_turn: false,
            successful_servers_last_turn: Default::default(),
            ran_last_turn: false,
            stolen_last_turn: false,
            acted: false,
            first_action_open: false,
            traced: false,
            failed_run: None,
            advancement_blocked: None,
            accessed_turn: None,
            scored_this_turn: false,
            scored_older_agenda: false,
            stolen_points: 0,
            last_stolen_points: 0,
            central_extra_access: 0,
            stolen_this_turn: false,
            stolen_outside_archives: false,
            purged: false,
            trashed_corp_this_turn: false,
            trashed_corp_last_turn: false,
            interference_last_turn: false,
            random_index: 0,
            disclosure: 0,
            known_pick: None,
            staged_allocation: None,
            recovery_stop: None,
            generation: 0,
            chance: Some(Chance::new(seed)),
            handles: Arc::new(Handles::new(seed.as_bytes())),
            next_handle: u64::from(next),
            next_row: 0,
            next_instruction: 0,
            prompt: None,
            queue: Default::default(),
            turn_order: None,
            runner_turn_order: None,
            passed: false,
            turn_passes: Default::default(),
            response_pass: None,
            corp_response_pass: None,
            start_interrupted: false,
            start_smart: None,
            encounter_smart: None,
            start_answer: None,
            combined: false,
            selected: Vec::new(),
            exchange: Vec::new(),
            revealed: Vec::new(),
            awaiting_cycle: Vec::new(),
            corp_revealed: None,
            archives_revealed: Vec::new(),
            looks: Default::default(),
            pool_version: trace7_catalog::CURRENT_CARD_POOL,
        })
    }

    /// Only after validating the authenticated game, revision, and scope.
    pub fn bind_recording(&mut self, seed: &str, formats: [&str; 2]) -> Result<()> {
        if !self.valid_result()
            || self.formats != formats
            || self.random_index > 9_007_199_254_740_991
            || self.pool_scope().is_err()
        {
            return Err("Unsupported rules checkpoint");
        }
        self.chance = Some(Chance::resume(seed.as_bytes(), self.random_index));
        self.handles = Arc::new(Handles::new(seed.as_bytes()));
        Ok(())
    }

    /// Validate the active continuation only when resuming play. A historical
    /// view needs the original handle key but never generates legal moves.
    pub fn bind(&mut self, seed: &str, formats: [&str; 2]) -> Result<()> {
        self.bind_recording(seed, formats)?;
        self.bind_run_owners()?;
        self.bind_granted_uses();
        crate::trace::bind_reducers(self);
        self.bind_exposures();
        self.bind_source_costs();
        crate::pay::validate_pending(self)?;
        self.refresh_prevention()?;
        self.validate_pending_instructions()?;
        self.validate_start_answer()?;
        self.validate_interface_payment()?;
        self.validate_trash_choice()?;
        if self
            .run
            .as_ref()
            .and_then(|r| r.last_encountered)
            .is_some_and(|uid| self.piece(uid).is_none())
        {
            return Err("Missing prior encounter");
        }
        // Only deferred losses are still in grip. A trash that has already
        // moved to a temporary discard slot may also have originated there.
        let mut grip_targets = self
            .runner_state
            .heap_targets
            .iter()
            .filter(|t| self.runner.hand.iter().any(|p| p.uid == t.uid));
        let replacing = self
            .prompt
            .filter(|p| matches!(p.effect, Effect::Corp(cards::CorpEffect::ReplaceHeapTrash)));
        for task in self.queue.iter() {
            match task {
                crate::effects::Task::Apply {
                    source,
                    effect: Effect::Corp(cards::CorpEffect::Orders(order)),
                    ..
                } => corp_extra::orders::install::validate(self, *source, *order)?,
                crate::effects::Task::RevealBids { result, .. } => {
                    result.validate(self)?;
                }
                crate::effects::Task::TraceBids { source, bid, .. } => {
                    crate::trace::validate(self, *source, *bid, false)?;
                }
                crate::effects::Task::DamageLosses {
                    losses, removed, ..
                }
                | crate::effects::Task::GripPayment { losses, removed } => {
                    let (error, parent, payment) = match task {
                        effects::Task::DamageLosses { hit, .. } => {
                            ("Invalid pending damage batch", *hit, false)
                        }
                        _ => ("Invalid pending grip payment", None, true),
                    };
                    if losses.len() > self.runner.hand.len() {
                        return Err(error);
                    }
                    let mut eligible = false;
                    for (i, uid) in losses.iter().enumerate() {
                        let card = self
                            .runner
                            .hand
                            .iter()
                            .find(|p| p.uid == *uid)
                            .ok_or(error)?;
                        if losses[..i].contains(uid) {
                            return Err(error);
                        }
                        // A created copy still pays the cost, but its own
                        // cleanup removes it without a replacement offer.
                        if payment && card.created {
                            if *removed == Some(*uid) {
                                return Err(error);
                            }
                            continue;
                        }
                        eligible = true;
                        if removed.is_none()
                            && !grip_targets.next().is_some_and(|t| {
                                t.uid == *uid
                                    && t.from == Location::Hand
                                    && t.parent == parent
                                    && t.installation.is_none()
                            })
                        {
                            return Err(error);
                        }
                    }
                    if !eligible {
                        return Err(error);
                    }
                    if let Some(uid) = removed {
                        if !losses.contains(uid)
                            || !self.has_heap_replacement()
                            || self.corp.identity.used != Some(self.serial)
                            || !self.runner_state.heap_targets.is_empty()
                            || replacing.is_some()
                        {
                            return Err(error);
                        }
                    } else if self.phase != Phase::Choice
                        || self.side != Side::Corp
                        || !self.can_replace_heap()
                        || !replacing.is_some_and(|p| {
                            p.owner == Side::Corp && p.source == self.corp.identity.uid
                        })
                    {
                        return Err(error);
                    }
                }
                _ => {}
            }
        }
        if grip_targets.next().is_some() {
            return Err("Missing pending grip loss");
        }
        if let Some(prompt) = self.prompt {
            match prompt.effect {
                Effect::Psi(corp) => crate::psi::validate(self, prompt.source, corp)?,
                Effect::Trace(bid) => crate::trace::validate(self, prompt.source, bid, true)?,
                Effect::Interrupt(cards::selection::Interrupt::TrashToReduce)
                    if crate::trace::reducible_source(self).is_none() =>
                {
                    return Err("Missing interruptible trace");
                }
                Effect::Resolve(event) => {
                    self.decision_for(prompt.source, event)?;
                }
                Effect::Corp(cards::CorpEffect::Orders(cards::Orders::TrashGripToBreak)) => {
                    self.validate_grip_break(prompt.source)?;
                }
                Effect::Corp(cards::CorpEffect::Orders(cards::Orders::ChooseAmount))
                    if corp_extra::orders::amount_seats(self, prompt.source)
                        != Some((self.side, prompt.owner)) =>
                {
                    return Err("Invalid amount decision");
                }
                Effect::Corp(cards::CorpEffect::Orders(order)) => {
                    corp_extra::orders::install::validate(self, prompt.source, order)?;
                }
                Effect::Order(_) if self.order_occurrences().nth(1).is_none() => {
                    return Err("Missing simultaneous abilities");
                }
                Effect::OfferExtraBreak(_)
                    if self.breaks_by(prompt.source) != prompt.prior_breaks =>
                {
                    return Err("Invalid trigger progress");
                }
                _ => {}
            }
        }
        Ok(())
    }
    /// Replacement can divert a card to removal. Until the controller
    /// answers it contributes to neither the heap nor heap-based modifiers.
    pub(crate) fn settled_discard(&self, owner: Side) -> impl Iterator<Item = &Piece> {
        self.player(owner)
            .discard
            .iter()
            .filter(move |p| owner == Side::Corp || !self.runner_state.pending_heap(p.uid))
    }

    pub fn player(&self, seat: Side) -> &Player {
        match seat {
            Side::Corp => &self.corp,
            Side::Runner => &self.runner,
        }
    }
    pub fn player_mut(&mut self, seat: Side) -> &mut Player {
        match seat {
            Side::Corp => &mut self.corp,
            Side::Runner => &mut self.runner,
        }
    }
    /// The server of a hosted card follows the entire host chain. This
    /// does not imply that a hosted piece of ice protects that server.
    pub(crate) fn installed_site(&self, mut uid: Uid) -> Option<&Server> {
        for _ in 0..=self.hosted.len() {
            if let Some(site) = self
                .servers
                .iter()
                .find(|s| s.root.iter().chain(&s.ice).any(|p| p.uid == uid))
            {
                return Some(site);
            }
            uid = self.piece(uid)?.host?;
        }
        None
    }

    pub fn server(&self, id: &str) -> Option<&Server> {
        self.servers.iter().find(|s| s.id == id)
    }
    pub fn server_mut(&mut self, id: &str) -> Option<&mut Server> {
        self.servers.iter_mut().find(|s| s.id == id)
    }

    pub(crate) fn remote_roots(&self) -> impl Iterator<Item = &Piece> {
        self.servers
            .iter()
            .filter(|s| !run::central(&s.id))
            .flat_map(Server::root_cards)
    }

    /// Printed target lists follow each server from ice to root. This
    /// differs from the internal walk used for UID lookups.
    pub fn corp_targets(&self) -> impl Iterator<Item = &Piece> {
        self.servers
            .iter()
            .flat_map(|s| s.ice.iter().chain(&s.root))
    }

    /// A printed instruction that targets any installed card also includes
    /// the Runner's rig, after the Corp's usual server order.
    pub(crate) fn installed_targets(&self) -> impl Iterator<Item = &Piece> {
        self.corp_targets().chain(&self.rig)
    }

    pub fn installed(&self) -> impl Iterator<Item = &Piece> {
        self.rig.iter().chain(
            self.servers
                .iter()
                .flat_map(|s| s.root.iter().chain(&s.ice)),
        )
    }
    pub fn piece(&self, uid: Uid) -> Option<&Piece> {
        self.piece_outside_payment(uid).or_else(|| {
            let payment = self.funding.as_ref()?;
            payment
                .detached_install()
                .or_else(|| payment.detached_event())
                .filter(|p| p.uid == uid)
        })
    }

    /// A replacement decision or spending reaction can pause installation.
    /// Keep each incoming handle alive without activating the card.
    pub(crate) fn waiting_installs(&self) -> impl Iterator<Item = &Piece> {
        self.queue.iter().filter_map(|task| match task {
            effects::Task::AfterProgramTrash { incoming, .. } => Some(incoming.as_ref()),
            effects::Task::PaidRunnerInstall(paid) => Some(paid.incoming()),
            _ => None,
        })
    }

    pub(crate) fn piece_outside_payment(&self, uid: Uid) -> Option<&Piece> {
        self.copies_outside_payment(uid).next()
    }

    pub(crate) fn copies_outside_payment(&self, uid: Uid) -> impl Iterator<Item = &Piece> {
        self.installed()
            .chain(self.run.as_ref().and_then(|r| r.temporary_ice()))
            .chain(self.corp.pieces())
            .chain(self.runner.pieces())
            .chain(self.hosted.iter())
            .chain(
                self.runner_pending
                    .as_ref()
                    .and_then(runner::Pending::incoming),
            )
            .chain(self.waiting_installs())
            .filter(move |p| p.uid == uid)
    }
    pub fn piece_mut(&mut self, uid: Uid) -> Option<&mut Piece> {
        self.rig
            .iter_mut()
            .chain(
                self.servers
                    .iter_mut()
                    .flat_map(|s| s.root.iter_mut().chain(&mut s.ice)),
            )
            .chain(self.run.as_mut().and_then(|r| r.temporary_ice_mut()))
            .chain(self.corp.pieces_mut())
            .chain(self.runner.pieces_mut())
            .chain(self.hosted.iter_mut())
            .find(|p| p.uid == uid)
    }
    pub fn next_handle(&self) -> u64 {
        self.next_handle
    }
    pub fn uid(&self, uid: Uid) -> String {
        let Some(card) = self.piece(uid) else {
            return String::new();
        };
        self.handle(card)
    }
    pub(crate) fn spend_power(&mut self, uid: Uid, count: u8) -> Result<()> {
        self.spend_power_for(uid, count, None).map(drop)
    }

    pub(crate) fn spend_power_for(
        &mut self,
        uid: Uid,
        count: u8,
        purpose: Option<CounterPurpose>,
    ) -> Result<Option<crate::EventRef>> {
        let p = self.piece_mut(uid).ok_or("Missing power target")?;
        p.spend_power(count)?;
        let (card, remaining) = (Source::from(&*p), p.power);
        Ok(self.record_counter_for(
            card,
            CounterKind::Power,
            -i16::from(count),
            remaining,
            purpose,
        ))
    }

    pub fn handle(&self, card: &Piece) -> String {
        self.public_handle(card.handle)
    }
    pub fn public_handle(&self, handle: u64) -> String {
        if handle & TEMPORARY != 0 {
            let turn = (handle ^ TEMPORARY) >> 16;
            let index = handle & u64::from(u16::MAX);
            return format!("encounter-{turn}-{index}");
        }
        self.handles.get(handle)
    }
    /// A new physical copy outside either registration needs a stable uid
    /// distinct from every original copy, even after rotating its handle.
    pub(crate) fn create_copy(&mut self, id: PrintId) -> Result<Piece> {
        let uid = Uid::try_from(self.next_handle).map_err(|_| "Too many issued copies")?;
        self.next_handle += 1;
        Ok(Piece::issued(uid, id))
    }

    pub(crate) fn create_event(&mut self, id: PrintId) -> Result<Uid> {
        if id.card().kind != Kind::Event {
            return Err("Expected a Runner event");
        }
        let mut card = self.create_copy(id)?;
        card.created = true;
        let uid = card.uid;
        self.runner.hand.push(card);
        Ok(uid)
    }

    pub fn rotate(&mut self, p: &mut Piece) {
        p.handle = self.next_handle;
        self.next_handle += 1;
    }
    pub fn random(&mut self, n: usize) -> usize {
        // Shuffling an unseen pile consumes entropy through shuffle() and
        // does not sample a visible outcome here.
        self.disclose();
        let rng = self.chance.as_mut().expect("bound position");
        let result = rng.random(n);
        self.random_index = rng.counter();
        result
    }
    /// Commit a single move in a shuffle batch. The remaining selections
    /// see the new piles immediately, while the shuffle reports the batch.
    pub(crate) fn return_for_shuffle(&mut self, p: Piece) {
        self.place_in_deck(p, false);
    }

    /// A created copy keeps its provenance even if it was installed facedown
    /// or hosted after creation. Its removal is public even when the other
    /// movements in the same shuffle are private.
    pub(crate) fn deck_entry(&mut self, p: Piece, from: Location) -> Option<Piece> {
        if p.created {
            self.place_removed(p, from, crate::cards::Removal::Cleanup);
            None
        } else {
            Some(p)
        }
    }

    pub(crate) fn place_from_hand(&mut self, p: Piece, bottom: bool) -> bool {
        let Some(p) = self.deck_entry(p, Location::Hand) else {
            return false;
        };
        self.place_in_deck(p, bottom);
        true
    }

    pub(crate) fn place_in_deck(&mut self, mut p: Piece, bottom: bool) {
        self.rotate(&mut p);
        p.faceup = false;
        let deck = self.edit_deck(p.id.card().side);
        if bottom {
            deck.push(p);
        } else {
            deck.insert(0, p);
        }
    }

    /// Shuffles are public, but neither the new order nor the origins of
    /// any private cards moved into the deck may be inferred here.
    pub fn shuffle(&mut self, seat: Side) {
        self.shuffle_and_record(seat, None);
    }

    /// Some searches shuffle the entire pile before extracting the chosen
    /// copy. Removing it first would change both RNG consumption and handles.
    pub(crate) fn shuffle_then_take(&mut self, side: Side, uid: Uid) -> Result<Piece> {
        if !self.player(side).deck.iter().any(|p| p.uid == uid) {
            return Err("Missing searched card");
        }
        self.shuffle(side);
        self.take(uid)
    }

    pub(crate) fn shuffle_batch(&mut self, side: Side, batch: crate::ShuffleBatch) {
        self.shuffle_and_record(side, Some(batch));
    }

    fn shuffle_and_record(&mut self, side: Side, batch: Option<crate::ShuffleBatch>) {
        self.shuffle_deck(side);
        self.record_occurrence(Occurrence::Shuffled { side, batch });
    }

    /// Use at the point of mutation. A return followed by a draw can
    /// leave the deck the same size and still change the Runner's offer.
    pub(crate) fn edit_deck(&mut self, seat: Side) -> &mut Vec<Piece> {
        if seat == Side::Runner {
            self.runner_state.stack.changed();
        }
        &mut self.player_mut(seat).deck
    }

    /// Scenario setup and mulligans have separate announcements.
    pub(crate) fn shuffle_deck(&mut self, seat: Side) {
        // Both seats learn that R&D was shuffled, never its new order or
        // which private card caused it. Opening deals are not public events.
        if seat == Side::Corp && self.phase != Phase::Mulligan {
            self.observed.rd_reordered();
        }
        let mut deck = std::mem::take(self.edit_deck(seat));
        let rng = self.chance.as_mut().expect("bound position");
        rng.shuffle(&mut deck);
        self.random_index = rng.counter();
        for card in &mut deck {
            self.rotate(card);
        }
        if seat == Side::Corp
            && let Some(run) = &mut self.run
        {
            // A shuffle creates new R&D objects. Keep the breach quota,
            // but no prior access can exclude one of the new candidates.
            run.returned_to_rd(&deck);
        }
        self.player_mut(seat).deck = deck;
    }
    pub(crate) fn shuffle_except(&mut self, seat: Side, keep: usize) {
        let mut candidates: Vec<_> = self.player(seat).hand.iter().map(|p| p.uid).collect();
        // Sample exceptions without replacement. Moving the other cards in
        // hand order preserves both the remainder and deterministic shuffle.
        let keep = keep.min(candidates.len());
        for _ in 0..keep {
            let i = self.random(candidates.len());
            candidates.remove(i);
        }
        self.player_mut(seat)
            .hand
            .sort_by_key(|p| candidates.contains(&p.uid));
        self.return_hand(seat, keep);
        self.shuffle_batch(seat, crate::ShuffleBatch::Hand(candidates.len()));
    }

    pub(crate) fn shuffle_hand_back(&mut self, seat: Side) {
        self.return_hand(seat, 0);
        self.shuffle(seat);
    }
    fn return_hand(&mut self, seat: Side, fixed: usize) {
        let mut hand = self.player_mut(seat).hand.split_off(fixed);
        if hand.iter().any(|p| p.created) {
            hand = hand
                .into_iter()
                .filter_map(|p| self.deck_entry(p, Location::Hand))
                .collect();
        }
        self.next_handle += hand.len() as u64;
        self.player_mut(seat)
            .deck
            .splice(0..0, hand.into_iter().rev());
    }
    /// Opening-stack abilities resolve on the shuffled deck before drawing.
    /// Mulligans only repeat the normal deal, never the identity setup.
    pub(crate) fn open_stack(&mut self, seat: Side) -> Result<()> {
        self.return_hand(seat, self.kept_opening(seat));
        self.shuffle_deck(seat);
        self.opening_triggers(seat)
    }

    pub(crate) fn opening_triggers(&mut self, seat: Side) -> Result<()> {
        let player = self.player(seat);
        let identity = player.identity.uid;
        let mut observers = Vec::new();
        for p in &player.deck {
            if definition(p.id).is_some_and(|d| d.opening_stack)
                && !observers.iter().any(|(print, _)| *print == p.id)
            {
                observers.push((p.id, p.uid));
            }
        }
        self.queue.push(crate::effects::Task::OpeningHand(seat));
        for (_, copy) in observers.into_iter().rev() {
            self.trigger_on(copy, Event::OpeningStack, Some(identity))?;
        }
        if let Some(print) = self
            .piece(identity)
            .and_then(|p| definition(p.id))
            .and_then(|d| d.starting_upgrade)
        {
            let id = trace7_catalog::id(print).map_err(|_| "Missing starting upgrade")?;
            let card = self.create_copy(id)?;
            let uid = card.uid;
            self.corp.resolving.push(card);
            return self.ask(
                Side::Corp,
                Side::Corp,
                uid,
                Effect::Corp(trace7_cards::CorpEffect::Orders(
                    trace7_cards::Orders::DestinationFor {
                        source: identity,
                        except_root: None,
                    },
                )),
            );
        }
        self.trigger_on(identity, Event::OpeningStack, Some(identity))
    }

    pub(crate) fn deal(&mut self, seat: Side) -> Result<()> {
        let fixed = self.kept_opening(seat);
        self.return_hand(seat, fixed);
        self.shuffle_deck(seat);
        let opening = self.opening_size(seat);
        self.draw(seat, opening - fixed)
    }

    pub(crate) fn trash_hand(&mut self, seat: Side) -> Result<()> {
        if seat.is_corp() {
            let cards = self.corp.hand.iter().map(|p| p.uid).collect();
            return self.trash_hq_group(cards, HqTrash::Private);
        }
        let hand = std::mem::take(&mut self.runner.hand);
        self.runner_state.check_grip |= !hand.is_empty();
        self.trash_grip_batch(hand)
    }

    /// These effects move a group to the heap atomically. Record one
    /// movement per physical card before any reaction can interrupt it.
    pub(crate) fn heap_batch(&mut self, start: usize, from: Location, by: Side) -> Result<()> {
        let mut movements = Vec::new();
        let replace = self.can_replace_heap();
        for index in start..self.runner.discard.len() {
            let card = Source::from(&self.runner.discard[index]);
            let movement = self.record_occurrence(Occurrence::Trash {
                card,
                from: from.clone(),
                by: Some(by),
                faceup: true,
                prevented_draw: false,
                payment: None,
                into_deck: false,
            });
            self.resolved_by(movement);
            movements.push((card.uid, movement));
            if replace {
                self.runner_state
                    .heap_targets
                    .push(runner::PendingHeapTarget::new(
                        card.uid,
                        from.clone(),
                        movement,
                    ));
            }
            if by == Side::Corp {
                self.faction_trash(card.print, movement)?;
            }
        }
        runner::trash_reactions(self, start, runner::TrashBatch::Cards(Some(by), &movements))
    }

    pub(crate) fn trash_grip_batch(&mut self, hand: Vec<Piece>) -> Result<()> {
        self.trash_from_grip(hand, Side::Runner)
    }

    pub(crate) fn trash_from_grip(&mut self, hand: Vec<Piece>, by: Side) -> Result<()> {
        let start = self.runner.discard.len();
        let mut movements = Vec::with_capacity(hand.len());
        let replace = self.can_replace_heap();
        for p in hand {
            let movement = self.record_occurrence(Occurrence::Trash {
                from: crate::Location::Hand,
                card: Source::from(&p),
                by: Some(by),
                faceup: true,
                prevented_draw: false,
                payment: None,
                into_deck: false,
            });
            self.resolved_by(movement);
            if by == Side::Corp {
                self.faction_trash(p.id, movement)?;
            }
            movements.push((p.uid, movement));
            if replace && !p.created {
                self.runner_state
                    .heap_targets
                    .push(runner::PendingHeapTarget::new(
                        p.uid,
                        Location::Hand,
                        movement,
                    ));
            }
            self.place_grip_loss(p, movement, false);
        }
        runner::trash_reactions(self, start, runner::TrashBatch::Cards(Some(by), &movements))
    }

    fn place_grip_loss(&mut self, mut card: Piece, parent: Option<EventRef>, replaced: bool) {
        card.faceup = true;
        if replaced || card.created {
            let reason = if replaced {
                cards::Removal::ReplaceTrash
            } else {
                cards::Removal::Cleanup
            };
            self.during_event(parent, |g| g.place_removed(card, Location::Hand, reason));
        } else {
            self.discard_card(card);
        }
    }
    pub fn draw(&mut self, seat: Side, count: usize) -> Result<()> {
        self.prepare_draw(seat, count, false)
    }
    pub(crate) fn draw_together(&mut self, count: usize) -> Result<()> {
        self.prepare_draw(Side::Runner, count, true)
    }
    /// Keep the count even while no limiter is active. Rezzing a card
    /// between draws does not reset a per-turn allowance.
    pub(crate) fn runner_draw_limit(&self) -> usize {
        if self.runner_state.draw_blocked {
            return 0;
        }
        if self.active != Side::Runner {
            return usize::MAX;
        }
        self.corp_sources()
            .filter_map(|p| definition(p.id))
            .flat_map(|d| d.modifiers)
            .filter_map(|m| match *m {
                cards::Modifier::RunnerDrawLimit(cap) => Some(usize::from(
                    u16::from(cap).saturating_sub(self.runner_state.drawn),
                )),
                _ => None,
            })
            .min()
            .unwrap_or(usize::MAX)
    }

    pub(crate) fn first_draw_filter(&self) -> Option<Uid> {
        runner::active(self)
            .find(|p| {
                definition(p.id)
                    .is_some_and(|d| d.modifiers.contains(&cards::Modifier::FilterFirstDraw))
            })
            .map(|p| p.uid)
    }

    fn prepare_draw(&mut self, seat: Side, count: usize, shared: bool) -> Result<()> {
        if seat == Side::Runner && self.runner_draw_limit() == 0 {
            return if shared {
                self.draw(Side::Corp, count)
            } else {
                Ok(())
            };
        }
        if seat == Side::Runner
            && self.serial > 0
            && count > 0
            && self.runner_state.draw_turn.replace(self.serial) != Some(self.serial)
            && !self.runner.deck.is_empty()
            && let Some(source) = self.first_draw_filter()
        {
            let n = u16::try_from(count).map_err(|_| "Draw limit")?;
            let effect = if shared {
                Effect::BottomBeforeSharedDraw(n)
            } else {
                Effect::BottomBeforeDraw(n)
            };
            let seen = self.runner.deck.iter().take(count + 1).map(|p| p.id);
            self.looks[seat as usize].extend(seen.clone().map(|id| (seat, id)));
            if self.activity.is_some() {
                self.record_interruption(
                    source,
                    crate::Occurrence::Look {
                        side: seat,
                        deck: seat,
                        ids: seen.collect(),
                        public_count: false,
                        revealed: false,
                    },
                );
                if self
                    .queue
                    .origin()
                    .is_some_and(|o| o.cause == crate::Cause::Rule(crate::Rule::Action))
                {
                    self.record_occurrence(crate::Occurrence::BottomDrawPending { side: seat });
                }
            }
            return self.ask(seat, seat, source, effect);
        }
        if shared {
            return self.shared_draw_into_hand(count);
        }
        self.draw_into_hand(seat, count)
    }
    fn first_draw_bonus(&self, count: usize) -> usize {
        if self.serial == 0 || count == 0 || self.drew_corp {
            return 0;
        }
        self.corp_sources()
            .filter(|p| {
                definition(p.id)
                    .is_some_and(|d| d.modifiers.contains(&cards::Modifier::ExtraFirstCorpDraw))
            })
            .count()
    }

    /// Check exhaustion after any before-draw effects, before either
    /// player moves a card. Handles are issued in active-player order.
    pub(crate) fn shared_draw_into_hand(&mut self, count: usize) -> Result<()> {
        let required = count.saturating_add(self.first_draw_bonus(count));
        if self.corp.deck.len() < required {
            self.exhausted(required);
            return Ok(());
        }
        self.draw_into_hand(self.active, count)?;
        self.draw_into_hand(self.active.other(), count)
    }

    pub(crate) fn draw_into_hand(&mut self, seat: Side, count: usize) -> Result<()> {
        self.draw_batch_into_hand(seat, count, None)
    }

    pub(crate) fn basic_corp_draw(&mut self) -> Result<()> {
        self.draw_batch_into_hand(Side::Corp, 1, Some(Event::BasicCorpCardDrawn))
    }

    fn draw_batch_into_hand(
        &mut self,
        seat: Side,
        count: usize,
        reason: Option<Event>,
    ) -> Result<()> {
        let extra = if seat.is_corp() {
            self.first_draw_bonus(count)
        } else {
            0
        };
        let count = count.saturating_add(extra);
        if seat.is_corp() && self.corp.deck.len() < count {
            self.exhausted(count);
            return Ok(());
        }
        let mut n = count.min(self.player(seat).deck.len());
        // Opening hands and mulligans precede the first turn. They cannot
        // consume an allowance that applies during a player's turn.
        if seat == Side::Runner && self.serial > 0 {
            n = n.min(self.runner_draw_limit());
            self.runner_state.drawn = self
                .runner_state
                .drawn
                .saturating_add(u16::try_from(n).unwrap_or(u16::MAX));
        }
        let next = self.next_handle;
        self.next_handle += n as u64;
        if seat == Side::Runner && n > 0 {
            self.runner_state.stack.drew(n);
        }
        // Capture the actual draw after filters and draw limits, before
        // any reaction can draw another card or move one of this batch.
        let p = self.player_mut(seat);
        for (i, mut piece) in p.deck.drain(..n).enumerate() {
            piece.handle = next + i as u64;
            p.hand.push(piece);
        }
        if n > 0 {
            self.disclose();
        }
        // An access reaction can draw the card being accessed out of R&D.
        // Close only that access, after its draw observers resolve. Cards
        // drawn from earlier positions must not consume another access.
        if seat == Side::Corp
            && let Some(uid) = self.accessed_card()
            && self.corp.hand[self.corp.hand.len() - n..]
                .iter()
                .any(|p| p.uid == uid)
        {
            self.defer_access_end(uid);
        }
        let draw = if n > 0 && self.activity.is_some() {
            let hand = &self.player(seat).hand;
            let cards = hand[hand.len() - n..]
                .iter()
                .map(crate::Source::from)
                .collect();
            self.record_occurrence(Occurrence::Draw { side: seat, cards })
        } else {
            None
        };
        self.resolved_by(draw);
        self.during_event(draw, |g| {
            g.draw_reactions(seat, n, next, extra, draw, reason)
        })
    }

    fn draw_reactions(
        &mut self,
        seat: Side,
        n: usize,
        next: u64,
        extra: usize,
        draw: Option<EventRef>,
        reason: Option<Event>,
    ) -> Result<()> {
        if seat == Side::Runner
            && let Some(source) = self.runner_state.bottom_after_draw.take()
            && n > 0
        {
            let pick = cards::selection::RunnerPile::BottomDrawn {
                first: next,
                count: n as u16,
            };
            self.effects(seat, source, &[crate::Effect::RunnerPile(pick)])?;
        }
        if extra > 0 {
            self.draw_replacements.clear();
            self.draw_batch = Some(next..self.next_handle);
        }
        if n > 0 && self.serial > 0 {
            let event = if seat == Side::Corp {
                self.observed.corp_draws = self.observed.corp_draws.saturating_add(n as u64);
                Event::CorpCardDrawn
            } else {
                Event::RunnerCardDrawn
            };
            // One draw can give each player several simultaneous abilities.
            // Bind each to its physical subject now, before resolving any of
            // them. Costs and eligible destinations are checked on resolution.
            let hand = &self.player(seat).hand;
            let drawn = &hand[hand.len() - n..];
            let mut group = ReactionGroup::default();
            // Choosing cards to put back is simultaneous with individual
            // draw triggers. Already installed cards leave the drawn batch.
            if extra > 0 {
                group.corp.extend(
                    self.rezzed_root_observers(Event::FirstCorpDraw)
                        .map(|root| {
                            crate::triggers::CorpInstruction::new(root.uid, Event::FirstCorpDraw)
                                .for_target(self.corp.identity.uid, draw)
                        }),
                );
            }
            for root in self.rezzed_root_observers(event) {
                for card in drawn {
                    if cards::effects_on(root.id, event, Some(card.uid), Some(card.id))
                        .next()
                        .is_some()
                    {
                        group.corp.push(
                            crate::triggers::CorpInstruction::new(root.uid, event)
                                .for_target(card.uid, draw),
                        );
                    }
                }
            }
            for event in std::iter::once(event).chain(reason) {
                for source in runner::active(self).filter(|p| self.matches_trigger(p, event)) {
                    for card in drawn {
                        if let Some(mut observer) =
                            runner::Trigger::new(self, source, event, Some(card.uid))
                        {
                            observer.parent = draw;
                            group.runner.push(observer);
                        }
                    }
                }
            }
            group.queue(self, event)?;
        }
        if n > 0 && self.serial > 0 {
            match seat {
                Side::Runner
                    if self.runner_state.first_draw_resolved.replace(self.serial)
                        != Some(self.serial) =>
                {
                    let event = Event::FirstRunnerDraw;
                    let mut sources: Vec<_> = self
                        .corp
                        .scored
                        .iter()
                        .filter(|p| self.matches_trigger(p, event))
                        .map(|p| p.uid)
                        .collect();
                    if self.matches_trigger(&self.corp.identity, event) {
                        self.corp.identity.used = Some(self.serial);
                        sources.insert(0, self.corp.identity.uid);
                    }
                    self.order_triggers(event, None, sources)?;
                }
                Side::Runner => {}
                Side::Corp if std::mem::replace(&mut self.drew_corp, true) => {
                    self.trigger_current(Side::Runner, Event::FurtherCorpDraw)?;
                }
                Side::Corp => {}
            }
        }
        Ok(())
    }
    /// A card effect may also specify a negative gain.
    /// Printed card payouts are distinct from a click, a system grant, or
    /// moving a credit between pools. Each payout is one occurrence.
    pub(crate) fn card_gain(&mut self, source: Uid, side: Side, amount: i16) -> Result<()> {
        self.card_income(source, side, amount, Pool::Credits)
            .map(|_| ())
    }

    pub(crate) fn card_income(
        &mut self,
        source: Uid,
        side: Side,
        amount: i16,
        pool: Pool,
    ) -> Result<Option<crate::EventRef>> {
        self.card_income_for(source, side, amount, pool, None)
    }

    pub(crate) fn card_income_for(
        &mut self,
        source: Uid,
        side: Side,
        amount: i16,
        pool: Pool,
        purpose: Option<crate::PaymentReason>,
    ) -> Result<Option<crate::EventRef>> {
        let receipt = self.income(side, amount, pool, purpose)?;
        if side == Side::Corp && amount > 0 {
            self.during_event(receipt, |g| g.after_card_income(source))?;
        }
        Ok(receipt)
    }

    /// A second card can gain credits while a subroutine, payment or trace
    /// is resolving. Give its reward its own journal entry under that event.
    pub(crate) fn income_from(&mut self, source: Uid, amount: i16) -> Result<()> {
        let p = self.piece(source).ok_or("Missing income source")?;
        let (paid, payout) = self.modifier_income(crate::Source::from(p), amount);
        if paid > 0 {
            self.during_event(payout, |g| g.after_card_income(source))?;
        }
        Ok(())
    }

    fn after_card_income(&mut self, source: Uid) -> Result<()> {
        if !std::mem::replace(&mut self.corp_income, true) {
            crate::runner::notify_on(self, Event::FirstCorpIncome, Some(source))?;
        }
        let Some(p) = self.piece(source) else {
            return Ok(());
        };
        let first =
            !self.agenda_op_credit && matches!(p.id.card().kind, Kind::Agenda | Kind::Operation);
        if !definition(p.id)
            .is_some_and(|d| d.triggers.iter().any(|t| t.on == Event::OtherCardIncome))
        {
            self.trigger_rezzed_roots(Event::OtherCardIncome)?;
        }
        if first {
            self.agenda_op_credit = true;
            self.trigger(self.corp.identity.uid, Event::FirstAgendaOpCredit)?;
        }
        Ok(())
    }

    pub(crate) fn gain(&mut self, side: Side, amount: i16) -> Result<()> {
        self.income(side, amount, Pool::Credits, None).map(|_| ())
    }

    fn income(
        &mut self,
        side: Side,
        amount: i16,
        pool: Pool,
        purpose: Option<crate::PaymentReason>,
    ) -> Result<Option<crate::EventRef>> {
        if amount < 0 {
            self.lose_credits(side, amount.saturating_neg());
            return Ok(None);
        }
        let credits = &mut self.player_mut(side).credits;
        *credits = credits.checked_add(amount).ok_or("Credit limit")?;
        Ok(self.record_income_for(side, pool, amount, purpose))
    }

    /// Loss, unlike payment, is limited to the credits on hand.
    /// Once per demand, independent of how many accounts funded it. A run
    /// suspended for a separate access or already ending no longer qualifies.
    pub(crate) fn corp_demand(&mut self, price: i16) {
        if price > 0 && self.active_run().is_some() {
            self.reward_corp_modifier(|m| match m {
                cards::Modifier::DemandIncome(n) => Some(n),
                _ => None,
            });
        }
    }

    pub(crate) fn lose_to_corp(&mut self, amount: i16) -> i16 {
        let (lost, loss) = self.credit_loss(Side::Runner, amount);
        self.during_event(loss, |g| g.corp_demand(lost));
        lost
    }

    /// A transfer pays the controller for the opponent's actual loss. Only the
    /// dependent gain inherits that receipt. An intervening instruction
    /// still resolves when nothing was lost, under the original activation.
    pub(crate) fn credit_transfer(
        &mut self,
        owner: Side,
        source: Uid,
        event: Option<Event>,
        terms: cards::economy::Transfer,
    ) -> Result<()> {
        let (lost, loss) = self.credit_loss(owner.other(), terms.maximum);
        if owner == Side::Corp {
            self.during_event(loss, |g| g.corp_demand(lost));
        }
        let (_, gain) = terms.payout(i64::from(lost));
        let gain = i16::try_from(gain).map_err(|_| "Transfer exceeds the credit limit")?;
        if let Some(before) = terms.before_gain() {
            // The stack resolves in reverse order. Bind the payout before
            // opening a window that can suspend or prevent the first effect.
            if gain > 0 {
                self.during_event(loss, |g| {
                    g.enqueue(owner, source, event, &[Effect::Gain(gain)])
                });
            }
            self.enqueue(owner, source, event, &[before]);
        } else if gain > 0 {
            self.during_event(loss, |g| g.card_gain(source, owner, gain))?;
        }
        Ok(())
    }

    pub(crate) fn reveal_by_corp(&mut self, print: PrintId) {
        self.corp_reveal(print, None);
    }

    /// A failed or declined rez reveals this installation. A replacement or
    /// a new installation of the same physical card must remain unknown.
    pub(crate) fn reveal_if_unrezzed(&mut self, target: Source) {
        let Some(card) = self
            .servers
            .iter_mut()
            .flat_map(|s| s.ice.iter_mut().chain(&mut s.root))
            .find(|p| Source::from(&**p) == target && !p.rezzed)
        else {
            return;
        };
        card.remember_installation();
        self.reveal_by_corp(target.print);
    }

    pub(crate) fn reveal_from_rd(&mut self, print: PrintId) -> Option<EventRef> {
        self.corp_reveal(print, Some(Location::Deck))
    }

    /// Record only the origin the instruction discloses. A reveal can name
    /// the print without identifying a particular pile or physical copy.
    pub(crate) fn corp_reveal(
        &mut self,
        print: PrintId,
        from: Option<Location>,
    ) -> Option<EventRef> {
        self.reveal_one(Side::Corp, print, from)
    }

    pub(crate) fn reveal_grip_by_corp(&mut self) {
        self.reveal_grip(Side::Corp, false);
    }

    /// The instruction identifies the player revealing the grip. A Corp
    /// source can instead require the Runner to perform the reveal.
    pub(crate) fn reveal_grip(&mut self, actor: Side, by_source: bool) {
        if !self.runner.hand.is_empty() {
            let ids = crate::visibility::hand_prints(self.runner.hand.iter().map(|p| p.id));
            self.reveal_group(actor, ids, Some(crate::Location::Hand), by_source);
        }
    }

    pub(crate) fn reveal_hq(&mut self) {
        if !self.corp.hand.is_empty() {
            let ids = crate::visibility::hand_prints(self.corp.hand.iter().map(|p| p.id));
            self.reveal_group(Side::Corp, ids, Some(crate::Location::Hand), true);
        }
    }

    pub(crate) fn reveal_rd(&mut self, count: usize) {
        if count > 0 && !self.corp.deck.is_empty() {
            self.reveal_top(Side::Corp, Side::Corp, count);
        }
    }

    pub(crate) fn first_corp_reveal(&mut self) {
        if self.corp_revealed != Some(self.serial) {
            self.corp_revealed = Some(self.serial);
            self.reward_corp_modifier(|m| match m {
                cards::Modifier::RevealIncome(n) => Some(n),
                _ => None,
            });
        }
    }

    fn reward_corp_modifier(&mut self, credit: impl Fn(cards::Modifier) -> Option<i16>) {
        let id = &self.corp.identity;
        if let Some(amount) =
            definition(id.id).and_then(|d| d.modifiers.iter().copied().find_map(credit))
            && !self.suppressed(id.uid)
        {
            self.modifier_income(crate::Source::from(id), amount);
        }
    }

    pub(crate) fn lose_credits(&mut self, side: Side, amount: i16) -> i16 {
        self.credit_loss(side, amount).0
    }

    /// The loss can trigger several siblings, each caused by the same
    /// actual pool change, even if an intervening reaction paid out.
    fn credit_loss(&mut self, side: Side, amount: i16) -> (i16, Option<EventRef>) {
        if side == Side::Runner && self.locked_pool_event().is_some() {
            return (0, None);
        }
        let credits = &mut self.player_mut(side).credits;
        let lost = amount.clamp(0, *credits);
        *credits -= lost;
        let loss = self.record_income(side, Pool::Credits, -lost);
        if side == Side::Runner && lost > 0 && self.runner.credits == 0 {
            self.during_event(loss, runner::emptied_pool);
        }
        // A loss is a single occurrence even when all credits are lost.
        // Normal payments never pass through this path.
        if side == Side::Corp && lost > 0 {
            self.during_event(loss, |g| {
                runner::reward_modifiers(g, |m| match m {
                    cards::Modifier::CorpLossReward(n) => Some(n),
                    _ => None,
                });
            });
        }
        (lost, loss)
    }

    pub fn pay(&mut self, side: Side, cost: i16) -> Result<()> {
        self.pay_pool(side, cost, crate::PaymentReason::Cost)
            .map(|_| ())
    }

    pub(crate) fn pay_pool(
        &mut self,
        side: Side,
        cost: i16,
        purpose: crate::PaymentReason,
    ) -> Result<Option<crate::EventRef>> {
        if cost > 0 && side == Side::Runner && self.locked_pool_event().is_some() {
            return Err("The Runner credit pool is locked");
        }
        let p = self.player_mut(side);
        if cost < 0 || cost > p.credits {
            return Err("Insufficient credits");
        }
        p.credits -= cost;
        let payment = self.record_payment(side, Pool::Credits, cost, purpose);
        if side == Side::Runner && cost > 0 && self.runner.credits == 0 {
            self.during_event(payment, runner::emptied_pool);
        }
        Ok(payment)
    }
    pub fn spend(&mut self, side: Side, clicks: u8) -> Result<()> {
        self.debit_clicks(side, clicks, ClickPayment::Action)
    }

    /// A click to activate a play from a public discard pile has its
    /// own receipt before the play, even if a later effect refunds it.
    pub(crate) fn spend_replay(&mut self, side: Side, clicks: u8) -> Result<()> {
        self.debit_clicks(side, clicks, ClickPayment::Replay)
    }

    /// A paid toll has an independent cost receipt, even when the runner
    /// chooses it while resolving a Corp instruction.
    pub(crate) fn spend_toll(&mut self, clicks: u8) -> Result<()> {
        self.debit_clicks(Side::Runner, clicks, ClickPayment::Encounter)
    }

    pub(crate) fn spend_run_clicks(
        &mut self,
        clicks: u8,
        sources: Vec<(crate::Source, u8)>,
    ) -> Result<()> {
        self.debit_clicks(Side::Runner, clicks, ClickPayment::Run(sources))
    }

    fn first_runner_click_sources(&self) -> impl Iterator<Item = (Uid, i16)> {
        self.corp_sources()
            .filter_map(|p| Some((p.uid, definition(p.id)?.first_runner_click_income()?)))
    }

    pub(crate) fn first_runner_click_pending(&self) -> bool {
        self.runner_state.first_click_spent != Some(self.serial)
    }

    /// Immediate Corp income if the Runner spends a click now. A later
    /// run can still require repayment at its destination.
    pub fn first_runner_click_income(&self) -> i16 {
        if !self.first_runner_click_pending() {
            return 0;
        }
        self.first_runner_click_sources()
            .fold(0i16, |total, (_, n)| total.saturating_add(n))
    }

    fn debit_clicks(&mut self, side: Side, clicks: u8, cost: ClickPayment) -> Result<()> {
        let old = self.player(side).clicks;
        self.player_mut(side).clicks = old.checked_sub(clicks).ok_or("Insufficient clicks")?;
        let source = match &cost {
            ClickPayment::Run(sources) if sources.len() == 1 => Some(sources[0].0),
            _ => None,
        };
        self.record_clicks(side, old, source);
        let debit = if self.activity.is_some()
            && clicks > 0
            && (!matches!(cost, ClickPayment::Action) || self.queue.activation_paid(side, clicks))
        {
            let payment = self.record_occurrence(crate::Occurrence::Clicks {
                side,
                amount: -i16::from(clicks),
                spent: true,
            });
            match cost {
                ClickPayment::Action | ClickPayment::Replay => {
                    if let Some(payment) = payment {
                        self.queue.anchor_activation(payment)
                    }
                }
                ClickPayment::Run(sources) => {
                    self.record_child(payment, crate::Occurrence::RunToll { sources });
                }
                ClickPayment::Encounter => {}
            }
            payment
        } else {
            None
        };
        if side == Side::Runner && clicks > 0 {
            self.during_event(debit, |g| g.after_run_click_loss(clicks, debit))?;
            if self.first_runner_click_pending() {
                self.runner_state.first_click_spent = Some(self.serial);
                let income: Vec<_> = self.first_runner_click_sources().collect();
                for (uid, amount) in income {
                    self.during_event(debit, |g| g.income_from(uid, amount))?;
                    if self.phase == Phase::Action {
                        self.runner_state.action_income.push(uid);
                    }
                }
            }
        }
        // Paying a click before the action phase also precludes Priority
        // cards. A lost click is not a payment and does not enter here.
        if self.active == side && clicks > 0 {
            if self.phase == Phase::Action && !self.acted {
                self.first_action_open = true;
            }
            self.acted = true;
        }
        Ok(())
    }
    pub(crate) fn lose_clicks(&mut self, side: Side, n: u8) -> Result<()> {
        let old = self.player(side).clicks;
        self.player_mut(side).clicks = old.saturating_sub(n);
        self.record_clicks(side, old, None);
        let lost = old.min(n);
        if lost == 0 {
            return Ok(());
        }
        let loss = self.record_occurrence(crate::Occurrence::Clicks {
            side,
            amount: -i16::from(lost),
            spent: false,
        });
        if side == Side::Runner {
            self.during_event(loss, |g| g.after_run_click_loss(lost, loss))?;
            self.runner_state.click_losses = self.runner_state.click_losses.saturating_add(1);
            if runner::genetics(self, self.runner_state.click_losses) {
                let refunds = runner::modifier_rewards(self, |m| match m {
                    cards::Modifier::RefundLostClicks(n) => Some(n),
                    _ => None,
                });
                for (source, refund) in refunds {
                    self.during_event(loss, |g| {
                        g.with_source(Cause::Card(source), |g| g.gain_clicks(side, refund))
                    })?;
                }
            }
        }
        Ok(())
    }

    fn after_run_click_loss(&mut self, count: u8, payment: Option<EventRef>) -> Result<()> {
        let Some(r) = self
            .run
            .as_mut()
            .filter(|r| r.phase != crate::run::Window::RunEnd)
        else {
            return Ok(());
        };
        r.click_lost = r.click_lost.saturating_add(count);
        let event = Event::FirstRunClickLost;
        if self.runner_state.lost_click_in_run.replace(self.serial) != Some(self.serial)
            && self.matches_trigger(&self.corp.identity, event)
        {
            let observer = crate::triggers::CorpInstruction::new(self.corp.identity.uid, event);
            self.corp_cost_reactions(event, payment, vec![observer])?;
        }
        if self.run_click_drains_pool() {
            self.lose_to_corp(self.runner.credits);
        }
        Ok(())
    }

    pub(crate) fn run_click_drains_pool(&self) -> bool {
        self.runner.credits > 0
            && self
                .run
                .as_ref()
                .is_some_and(|r| r.phase != crate::run::Window::RunEnd)
            && self
                .run_modifiers()
                .any(|m| m == trace7_cards::Modifier::LoseCreditsOnRunClick)
    }

    pub fn run_click_gains(&self) -> u8 {
        self.runner_state
            .run_clicks
            .filter(|&(turn, _)| turn == self.serial)
            .map_or(0, |(_, n)| n)
    }
    pub(crate) fn change_next_clicks(&mut self, amount: i16) -> Result<()> {
        self.next_clicks = self.next_clicks.checked_add(amount).ok_or("Click limit")?;
        if amount != 0 {
            self.record_reminder(crate::Occurrence::NextClicks {
                side: self.active.other(),
                amount,
            });
        }
        Ok(())
    }

    pub(crate) fn gain_clicks(&mut self, side: Side, count: u8) -> Result<()> {
        let before = self.player(side).clicks;
        self.player_mut(side).clicks = before.checked_add(count).ok_or("Click limit")?;
        self.record_clicks(side, before, None);
        if count > 0 {
            self.record_occurrence(crate::Occurrence::Clicks {
                side,
                amount: i16::from(count),
                spent: false,
            });
        }
        // A multi-click grant counts once, across all runs this turn.
        if side == Side::Runner && count > 0 && self.active_run().is_some() {
            self.runner_state.run_clicks =
                Some((self.serial, self.run_click_gains().saturating_add(1)));
        }
        Ok(())
    }
    pub(crate) fn has_winning_score(&self, side: Side) -> bool {
        self.player(side).points >= self.goal_for(side)
            && (side != Side::Corp
                || !runner::bonuses(self).any(|m| m == cards::Modifier::BlockCorpPointWin))
    }

    pub(crate) fn finish(&mut self, side: Side, reason: &str, mut outcome: Box<Outcome>) {
        if self.is_finished() {
            return;
        }
        // Check the two final totals together. Exchanges can cross both
        // thresholds in a single effect, with no decisive agenda award.
        let draw = matches!(reason, "points" | "puzzleSolved")
            && self.has_winning_score(Side::Corp)
            && self.has_winning_score(Side::Runner);
        let (side, reason) = match self.objective.as_ref() {
            _ if draw => {
                outcome = self.result_of(Finish::Other, None);
                (self.active, "simultaneousPoints")
            }
            Some(target) if target.solver == side && !target.accepts(reason) => {
                (side.other(), "wrongGoal")
            }
            _ => (side, reason),
        };
        if !draw && self.heist.is_some() && side == Side::Runner {
            self.winning_raid_breach();
        }
        if reason != "points" && matches!(outcome.detail, Finish::Agenda { .. }) {
            outcome.detail = Finish::Other;
        }
        self.outcome = Some(outcome);
        self.crossings = [None, None];
        self.side = side;
        self.winner = (!draw).then_some(side);
        self.reason = Some(reason.to_string());
        if let Some(log) = &mut self.queue.cascades {
            log.finish_all(reason == "concession");
        }
        self.phase = Phase::Finished;
        self.funding = None;
        self.prevention = None;
        self.prompt = None;
        self.start_answer = None;
        self.queue.clear();
    }
    pub fn damage(&mut self, amount: usize, kind: Damage) -> Result<()> {
        self.offer_damage(None, amount, kind, crate::prevention::After::Continue)
    }

    #[cfg(test)]
    pub(crate) fn suffer_damage(&mut self, amount: usize, kind: Damage) -> Result<DamageReport> {
        self.suffer_damage_with(amount, kind, &[], None, Side::Corp)
            .map(|(report, _)| report)
    }

    pub(crate) fn suffer_damage_with(
        &mut self,
        amount: usize,
        kind: Damage,
        selected: &[Uid],
        formula: Option<crate::cards::behavior::DamageFormula>,
        actor: Side,
    ) -> Result<(DamageReport, Option<EventRef>)> {
        let core = kind == Damage::Core;
        let installed_source = self.activity.is_some()
            && self
                .queue
                .origin()
                .and_then(|o| o.cause.source())
                .is_some_and(|source| {
                    self.installed()
                        .any(|p| p.uid == source.uid && p.handle == source.handle)
                });
        let mut report = DamageReport::default();
        // Lethal damage ends the game before sampling any cards, revealing
        // the grip to the opponent or changing the Runner's hand limit.
        let amount = if amount > self.runner.hand.len() {
            let identity = &self.corp.identity;
            if identity.face == 0
                || self.suppressed(identity.uid)
                || !definition(identity.id).is_some_and(|d| {
                    d.modifiers
                        .contains(&trace7_cards::Modifier::PreventFlatlineOnReverse)
                })
            {
                let hit = self.record_occurrence(Occurrence::Damage {
                    kind,
                    amount,
                    formula,
                    installed_source,
                    lethal: true,
                    lost: Vec::new(),
                });
                self.fatal_damage(kind, amount, hit);
                return Ok((report, hit));
            }
            self.runner.hand.len()
        } else {
            amount
        };
        if amount > 0 {
            self.runner_state.damage_points = self
                .runner_state
                .damage_points
                .saturating_add(amount as u16);
            self.runner_state.damage_window = true;
        }
        if core {
            self.runner.core = self
                .runner
                .core
                .saturating_add(u8::try_from(amount).unwrap_or(u8::MAX));
        }
        // Sample without replacement before committing any movement. Move
        // each selected UID to the front while preserving the remaining
        // grip order, so a later random index addresses the same copy.
        let mut losses: Vec<_> = self.runner.hand.iter().map(|p| p.uid).collect();
        let mut lost = self.activity.as_ref().map(|_| Vec::with_capacity(amount));
        for index in 0..amount {
            let remaining = &mut losses[index..];
            let i = if let Some(uid) = selected.get(index) {
                remaining
                    .iter()
                    .position(|id| id == uid)
                    .ok_or("Missing damage selection")?
            } else {
                self.random(remaining.len())
            };
            remaining[..=i].rotate_right(1);
            let p = self
                .runner
                .hand
                .iter()
                .find(|p| p.uid == remaining[0])
                .ok_or("Missing damage selection")?;
            report.trashed.push(p.id);
            if let Some(cards) = &mut lost {
                cards.push(Source::from(p));
            }
        }
        losses.truncate(amount);
        let hit = lost.and_then(|lost| {
            self.record_occurrence(Occurrence::Damage {
                kind,
                amount,
                formula,
                installed_source,
                lethal: false,
                lost,
            })
        });
        if amount > 0 {
            self.resolve_damage_losses(kind, actor, hit, losses)?;
        }
        Ok((report, hit))
    }

    /// Damage trashes every selected card, including those that are removed
    /// instead of entering the heap. Resolve the entire batch before observers.
    pub(crate) fn commit_damage_losses(
        &mut self,
        kind: Damage,
        actor: Side,
        hit: Option<EventRef>,
        losses: &[Uid],
        removed: Option<Uid>,
    ) -> Result<()> {
        let start = self.runner.discard.len();
        let mut first_faction_trash = false;
        for &uid in losses {
            let i = self
                .runner
                .hand
                .iter()
                .position(|p| p.uid == uid)
                .ok_or("Missing damage selection")?;
            let card = self.runner.hand.remove(i);
            if actor == Side::Corp {
                first_faction_trash |= self.note_faction_trash(card.id);
            }
            self.place_grip_loss(card, hit, removed == Some(uid));
        }
        self.runner_state.check_grip |= self.runner.hand.is_empty();
        // Queue the active player's reactions last so they resolve first
        // even through a decision. Trash and damage share this window.
        let corp = self.damage_observers(kind, actor, first_faction_trash);
        self.simultaneous(
            |g| {
                g.during_event(hit, |g| {
                    g.corp_cost_reactions(Event::DamageSuffered, hit, corp)
                })
            },
            |g| {
                runner::trash_reactions(
                    g,
                    start,
                    runner::TrashBatch::Damage {
                        kind,
                        actor,
                        hit,
                        losses,
                    },
                )
            },
        )
    }

    /// Expire effects on this object when it leaves play. Keep paid costs,
    /// captured instructions and the history of the physical card. The same
    /// boundary applies when an encounter's temporary face ceases to exist.
    pub(crate) fn forget_installation(&mut self, piece: &Piece) {
        let uid = piece.uid;
        self.prefix_order.retain(|&p| p != uid);
        self.rez_marks
            .retain(|&(source, target)| source != uid && target != uid);
        self.ice_types.retain(|&(source, _)| source != uid);
        self.power_boosts.retain(|&(target, _)| target != uid);
        self.score_locks.retain(|lock| lock.target != Some(uid));
        self.runner_state.forget_installation(uid);
        if piece.id.card().side == Side::Runner {
            self.retire_runner_observers(piece);
        }
        if let Some(run) = self.run.as_mut() {
            run.including_suspended(|r| r.forget_installation(piece));
        }
    }

    /// Take a physical card out of its zone. Only an object already in
    /// play can lose an installation. A freshly selected program can
    /// still be waiting in the stack, grip or heap for its costs to settle.
    /// Relocating installed cards in play must leave their bindings intact.
    pub(crate) fn take(&mut self, uid: Uid) -> Result<Piece> {
        self.take_from_slot(uid, IceSlot::Vacated)
    }

    fn take_from_slot(&mut self, uid: Uid, slot: IceSlot) -> Result<Piece> {
        if let Some(card) = self.hosted.iter().find(|p| p.uid == uid)
            && let Some(host) = card.host
            && let Some(delta) = card.host_point_modifier()
        {
            self.apply_host_points(host, -delta)?;
        }
        let Self {
            corp,
            runner,
            rig,
            hosted,
            servers,
            ..
        } = self;
        self.runner_state.check_grip |= runner.hand.len() == 1 && runner.hand[0].uid == uid;
        // Resolve the original zone together with the physical copy. Only
        // leaving play turns a double-sided card back to its deck face.
        use crate::Location::{Deck, Discard, Hand, Hosted, Installed, Resolving};
        let zones = [
            (rig, Installed(None)),
            (hosted, Hosted),
            (&mut corp.hand, Hand),
            (&mut runner.hand, Hand),
            (&mut corp.deck, Deck),
            (&mut runner.deck, Deck),
            (&mut corp.resolving, Resolving),
            (&mut runner.resolving, Resolving),
            (&mut corp.discard, Discard),
            (&mut runner.discard, Discard),
        ];
        let (mut p, from) = zones
            .into_iter()
            .find_map(|(zone, from)| {
                zone.iter()
                    .position(|p| p.uid == uid)
                    .map(|i| (zone.remove(i), from))
            })
            .or_else(|| {
                servers.iter_mut().find_map(|site| {
                    if let Some(i) = site.root.iter().position(|p| p.uid == uid) {
                        return Some((site.root.remove(i), Installed(None)));
                    }
                    let i = site.ice.iter().position(|p| p.uid == uid)?;
                    if matches!(slot, IceSlot::Vacated)
                        && let Some(run) = &mut self.run
                    {
                        run.ice_removed_at(&site.id, i);
                    }
                    Some((site.ice.remove(i), Installed(None)))
                })
            })
            .ok_or("Missing physical copy")?;
        let from_deck = matches!(from, Deck);
        p.condition = false;
        if from_deck && p.id.card().side == Side::Runner {
            self.runner_state.stack.changed();
        }
        let in_play = matches!(from, Installed(_) | Hosted)
            || self.current.is_some_and(|active| active.source == uid);
        if in_play {
            // A heap reinstall can keep both the old turn and the public
            // handle. Moving between hosts in play never crosses this boundary.
            if p.id.card().side == Side::Runner {
                self.runner_state.installation_ids = true;
                p.incarnation = p
                    .incarnation
                    .checked_add(1)
                    .ok_or("Too many installations")?;
            }
            self.forget_installation(&p);
            if p.id.card().side == Side::Runner {
                self.named_cards.retain(|&(source, _)| source != uid);
            }
            if let Some(host) = p.host {
                self.expire_pump(host);
            }
        }
        if in_play
            && let Some(front) = definition(p.id).and_then(|d| {
                d.modifiers.iter().find_map(|m| match m {
                    cards::Modifier::FrontPrint(name) => Some(*name),
                    _ => None,
                })
            })
        {
            p.id = trace7_catalog::id(front).map_err(|_| "Missing front print")?;
        }
        // A previously blocked victory is checked after the entire move,
        // including a return to the grip or a removal from the game.
        if p.faceup
            && self.corp.points > 0
            && definition(p.id)
                .is_some_and(|d| d.modifiers.contains(&cards::Modifier::BlockCorpPointWin))
        {
            self.runner_state.recheck_corp_score = true;
        }
        if self.current.is_some_and(|c| c.source == uid) {
            self.current = None;
        }
        if let Some(raid) = &mut self.heist {
            raid.moved(uid, None);
        }
        if from_deck
            && self.known_pick != Some(uid)
            && !self.selected.contains(&uid)
            && self.accessed_card() != Some(uid)
        {
            self.disclose();
        }
        Ok(p)
    }
    fn hosted_losses(&self, uid: Uid) -> impl Iterator<Item = Uid> + '_ {
        self.rig
            .iter()
            .chain(&self.hosted)
            .chain(self.servers.iter().flat_map(|s| &s.root))
            .filter(move |p| p.host == Some(uid) && p.id.card().kind != Kind::Identity)
            .map(|p| p.uid)
    }

    // A simultaneous batch already includes its own hosted losses.
    // Leave each of those copies for its scheduled move.
    fn trash_hosted_except(
        &mut self,
        uid: Uid,
        remaining: &[Uid],
        redirects: &[trash::Redirect],
    ) -> Result<()> {
        // Printed guest identities leave the game with the host. They
        // never enter the heap or produce a trash event.
        while let Some(index) = self
            .hosted
            .iter()
            .position(|p| p.host == Some(uid) && p.id.card().kind == Kind::Identity)
        {
            let mut guest = self.hosted.remove(index);
            guest.host = None;
            self.runner.removed.push(guest);
        }
        loop {
            let Some(child) = self.hosted_losses(uid).find(|id| !remaining.contains(id)) else {
                break;
            };
            let loss = Trash {
                actor: None,
                reveal: true,
                cause: TrashCause::HostLost,
            };
            self.move_trashed(loss, child, None, remaining, redirects)?;
        }
        Ok(())
    }

    /// Uninstalling and trashing both remove counters and recursively
    /// trash hosted cards, but only trashing sends the card to discard.
    pub(crate) fn detach(&mut self, uid: Uid) -> Result<Piece> {
        self.uninstall(uid, IceSlot::Vacated)
    }

    /// An exchange uninstalls the departing copy and loses its hosted
    /// cards, but never shortens the route through the server.
    pub(crate) fn detach_for_replacement(&mut self, uid: Uid) -> Result<Piece> {
        self.uninstall(uid, IceSlot::Replaced)
    }

    fn uninstall(&mut self, uid: Uid, slot: IceSlot) -> Result<Piece> {
        let card = self.detach_copy(uid, slot)?;
        self.trash_hosted(uid)?;
        Ok(card)
    }

    /// Remove just this copy. A trash commits the host's destination before
    /// resolving the loss of its children, including their own replacements.
    fn detach_copy(&mut self, uid: Uid, slot: IceSlot) -> Result<Piece> {
        if self.run.is_some()
            && self
                .piece(uid)
                .is_some_and(|p| p.id.card().kind == Kind::Ice && self.advancement(p) > 0)
            && let Some(run) = self.run.as_mut()
        {
            run.including_suspended(|r| r.advanced_ice_left(uid));
        }
        // Capture the active host before the move clears its counters and
        // severs its location. A release bypasses the prevention window but
        // uses the same gain, attribution and listeners as other publicity.
        let departing = self.piece(uid);
        let bank = departing
            .filter(|p| p.credits > 0 && self.activity.is_some())
            .map(|p| (Source::from(p), p.credits, p.faceup || p.rezzed));
        if let Some(p) = departing
            && p.hosts_bad_publicity()
            && p.rezzed
            && !self.suppressed(uid)
        {
            let n = u8::try_from(p.publicity).map_err(|_| "Bad publicity limit")?;
            let host = self.activation(Cause::Card(Source::from(p)));
            self.queue.extend_card(
                Some(host),
                false,
                None,
                std::iter::once(effects::Task::GainBadPublicity(n)),
            );
        }
        // The same copy can return to hand, enter a score area, be removed,
        // or be trashed. All paths sever its reserve before rotating handles.
        if let Some((card, amount, public)) = bank {
            self.retire_credits(card, amount, public);
        }
        let mut p = self.take_from_slot(uid, slot)?;
        p.runner_seen = false;
        p.host = None;
        p.credits = 0;
        p.credit_spent = 0;
        p.empty = EmptyCounters::default();
        p.clear_advancement();
        p.scored_advancement = 0;
        p.scored_excess = 0;
        p.scored_turn = None;
        p.agenda = 0;
        p.publicity = 0;
        p.power = 0;
        p.virus = 0;
        p.installed = 0;
        p.advanced = 0;
        p.used = None;
        p.first_advanced = None;
        Ok(p)
    }

    /// A faceup card can replace its destination when it leaves the rig.
    /// Trash from grip/stack never qualifies, even for the same design.
    /// Remove a physical card as a cost or an effect. Capture its original
    /// location before detaching it can also clear a server or end access.
    pub(crate) fn remove_from_game(&mut self, uid: Uid) -> Result<()> {
        self.remove_with_reason(uid, crate::cards::Removal::Cleanup)
    }

    pub(crate) fn remove_with_reason(
        &mut self,
        uid: Uid,
        reason: crate::cards::Removal,
    ) -> Result<()> {
        if self.piece(uid).is_some_and(Piece::fixed_installation) {
            return Ok(());
        }
        let from = self.location_before_move(uid);
        if self.accessed_card() == Some(uid) {
            // The accessing ability can continue and open a decision after
            // its source leaves play. Capture the audience before moving it.
            crate::run::resolve_access(self, uid)?;
        }
        let card = self.detach(uid)?;
        self.place_removed(card, from, reason);
        Ok(())
    }

    /// Public removal is distinct from storage for deferred cards or
    /// temporary copies. A play that removes itself resolves exactly once,
    /// since FinishPlay will no longer find it in the resolving pile.
    pub(crate) fn place_removed(
        &mut self,
        mut card: Piece,
        from: crate::Location,
        reason: crate::cards::Removal,
    ) {
        let source = crate::Source::from(&card);
        card.faceup = true;
        card.rezzed = false;
        self.player_mut(card.id.card().side).removed.push(card);
        if from == crate::Location::Resolving {
            self.record_resolution(source, Some(reason), 0);
        } else {
            self.record_occurrence(crate::Occurrence::Removed {
                card: source,
                from,
                public: true,
                reason,
            });
        }
    }

    pub(crate) fn leave_play(&mut self, uid: Uid) -> Result<Option<Piece>> {
        if self.piece(uid).is_some_and(Piece::fixed_installation) {
            return Ok(None);
        }
        if self.remove_on_uninstall(uid)? {
            self.remove_from_game(uid)?;
            return Ok(None);
        }
        self.detach(uid).map(Some)
    }

    fn remove_on_uninstall(&mut self, uid: Uid) -> Result<bool> {
        if let Some(trigger) = self
            .rig
            .iter()
            .find(|p| p.uid == uid && p.faceup && !self.suppressed(uid))
            .and_then(|p| runner::Trigger::new(self, p, Event::Uninstalled, None))
        {
            if let Some(effects::Task::CostObservers(
                batch @ effects::CostObservers::Collecting { .. },
            )) = self.queue.last_mut()
            {
                batch.collect(vec![trigger]);
            } else {
                self.trigger(uid, Event::Uninstalled)?;
            }
        }
        let remove = self.rig.iter().any(|p| {
            p.uid == uid
                && p.faceup
                && definition(p.id)
                    .is_some_and(|d| d.modifiers.contains(&cards::Modifier::RemoveOnUninstall))
        });
        Ok(remove)
    }

    /// Reinstall effects count the printed cost even if the returned card
    /// replaces its own move to hand.
    pub(crate) fn return_to_hand(&mut self, uid: Uid) -> Result<i16> {
        let price = self
            .piece(uid)
            .ok_or("Missing card")?
            .id
            .card()
            .cost
            .unwrap_or_default();
        let (card, public) = self
            .piece(uid)
            .map(|p| (crate::Source::from(p), p.faceup || p.rezzed))
            .ok_or("Missing card")?;
        let from = self.location_before_move(uid);
        if let Some(p) = self.leave_play(uid)? {
            self.returned_card(p, card, from, public, true);
        }
        Ok(price)
    }

    /// Link to the installed copy before its handle rotates. Uninstall
    /// replacements can remove that copy instead, in which case no card
    /// actually returned to the stack.
    pub(crate) fn return_to_stack(&mut self, uid: Uid, bottom: bool) -> Result<bool> {
        let p = self.piece(uid).ok_or("Missing installed card")?;
        let card = Source::from(p);
        let public = p.faceup || p.rezzed;
        let from = self.location_before_move(uid);
        let Some(mut piece) = self
            .leave_play(uid)?
            .and_then(|p| self.deck_entry(p, Location::Installed(None)))
        else {
            return Ok(false);
        };
        self.record_occurrence(Occurrence::Returned {
            card,
            from,
            public,
            hand: None,
            reported: true,
        });
        piece.rezzed = false;
        piece.host = None;
        self.place_in_deck(piece, bottom);
        Ok(true)
    }

    /// The placement itself carries a private link to the old hand copy.
    /// A shuffle instead owns the whole batch and suppresses these links.
    pub(crate) fn place_hand_on_deck(&mut self, uid: Uid) -> Result<()> {
        self.hand_to_deck(uid, false).map(|_| ())
    }

    pub(crate) fn hand_to_deck(&mut self, uid: Uid, bottom: bool) -> Result<bool> {
        let piece = self.take(uid)?;
        let card = Source::from(&piece);
        let placed = self.place_from_hand(piece, bottom);
        if placed {
            self.record_occurrence(Occurrence::HandToDeck(card));
        }
        Ok(placed)
    }

    /// Announce a deliberate recovery using the card's visibility in its
    /// original pile, before the deck rotates its handle and turns it down.
    pub(crate) fn place_discard_on_deck(
        &mut self,
        side: Side,
        uid: Uid,
        bottom: bool,
    ) -> Result<()> {
        if !self.player(side).discard.iter().any(|p| p.uid == uid) {
            return Err("Missing discarded card");
        }
        let mut card = self.take(uid)?;
        let public = (side == Side::Runner || card.faceup).then_some(card.id);
        card.faceup = false;
        self.rotate(&mut card);
        if side == Side::Corp
            && let Some(run) = &mut self.run
        {
            run.returned_to_rd(std::slice::from_ref(&card));
        }
        let deck = self.edit_deck(side);
        if bottom {
            deck.push(card);
        } else {
            deck.insert(0, card);
        }
        self.record_occurrence(Occurrence::DiscardToDeck(side));
        self.ordered_placement(side, side, bottom, public);
        Ok(())
    }

    /// Deliberate placement is announced independently from any private
    /// hand transfer. Revealing candidates never makes the choice public.
    pub(crate) fn ordered_placement(
        &mut self,
        side: Side,
        actor: Side,
        bottom: bool,
        public: Option<PrintId>,
    ) {
        self.record_occurrence(Occurrence::DeckOrder {
            side,
            actor,
            bottom,
            public,
        });
    }

    pub(crate) fn returned_card(
        &mut self,
        mut piece: Piece,
        card: crate::Source,
        from: Location,
        public: bool,
        reported: bool,
    ) {
        self.rotate(&mut piece);
        piece.faceup = false;
        piece.rezzed = false;
        piece.host = None;
        piece.runner_seen = false;
        let hand = crate::Source::from(&piece);
        self.player_mut(piece.id.card().side).hand.push(piece);
        self.record_occurrence(crate::Occurrence::Returned {
            card,
            from,
            hand: Some(hand),
            public,
            reported,
        });
    }

    fn move_to_hand(&mut self, mut piece: Piece) -> Source {
        self.rotate(&mut piece);
        self.place_in_hand(piece)
    }

    fn place_in_hand(&mut self, mut piece: Piece) -> Source {
        piece.faceup = false;
        let card = Source::from(&piece);
        self.player_mut(piece.id.card().side).hand.push(piece);
        card
    }

    pub(crate) fn give_to_hand(&mut self, piece: Piece, from: Location) {
        let public = matches!(from, Location::Discard)
            && (piece.id.card().side == Side::Runner || piece.faceup);
        let card = self.move_to_hand(piece);
        self.record_occurrence(Occurrence::ToHand {
            card,
            from,
            public,
            revealed: false,
        });
    }

    /// Keep the reveal as the parent of a pending destination choice.
    /// The scope and the receipt for this copy survive the next checkpoint.
    pub(crate) fn reveal_for_destination(&mut self, uid: Uid) -> Result<()> {
        let print = self.piece(uid).ok_or("Missing revealed card")?.id;
        let from = self.location_before_move(uid);
        if let Some(reveal) = self.corp_reveal(print, Some(from)) {
            self.queue.resume_event(reveal);
        }
        Ok(())
    }

    /// The prompt supplies the exact copy. Keeping a revealed card in HQ
    /// still refreshes its private handle but does not cross a zone boundary.
    pub(crate) fn accept_revealed_to_hq(&mut self, uid: Uid) -> Result<()> {
        let from = self.location_before_move(uid);
        let piece = self.take(uid)?;
        let card = self.move_to_hand(piece);
        if from != Location::Hand {
            self.record_occurrence(Occurrence::ToHand {
                card,
                from,
                public: true,
                revealed: true,
            });
        }
        Ok(())
    }

    pub(crate) fn give_revealed_to_hand(
        &mut self,
        piece: Piece,
        from: Location,
        reveal: Option<EventRef>,
    ) {
        self.give_revealed_with_allocation(piece, from, reveal, None);
    }

    pub(crate) fn give_revealed_with_allocation(
        &mut self,
        mut piece: Piece,
        from: Location,
        reveal: Option<EventRef>,
        allocation: Option<legacy::Allocation>,
    ) {
        let card = if let Some(allocation) = allocation {
            piece.handle = allocation.handle;
            self.place_in_hand(piece)
        } else {
            self.move_to_hand(piece)
        };
        self.record_child(
            reveal,
            Occurrence::ToHand {
                card,
                from,
                public: true,
                revealed: true,
            },
        );
    }

    /// Access abilities pay before choosing any of their own costs. Direct
    /// and batch trash effects instead pay when each target is considered.
    /// Trashing from HQ is a Corp action. Keep the card facedown in
    /// Archives and allow reactions to observe it before it leaves HQ.
    /// Choose the whole batch without replacement before any trash reactions
    /// can alter HQ. Remaining cards preserve hand order.
    pub(crate) fn sample_hq(&mut self, count: u16) -> Vec<Uid> {
        let mut hand: Vec<_> = self.corp.hand.iter().map(|p| p.uid).collect();
        (0..hand.len().min(usize::from(count)))
            .map(|_| hand.remove(self.random(hand.len())))
            .collect()
    }

    /// Capture a single public reveal of the entire sample before any
    /// trash effects resolve. The original instruction remains suspended.
    pub(crate) fn reveal_and_trash_hq(&mut self, count: u16) -> Result<()> {
        if usize::from(count) > self.corp.hand.len() {
            return Err("Not enough cards in HQ.");
        }
        let chosen = self.sample_hq(count);
        if chosen.is_empty() {
            return Ok(());
        }
        let ids = chosen
            .iter()
            .map(|&uid| self.piece(uid).map(|p| p.id).ok_or("Missing card in HQ"))
            .collect::<Result<_>>()?;
        self.reveal_group(Side::Corp, ids, Some(crate::Location::Hand), false);
        self.trash_hq_group(chosen, HqTrash::Revealed)
    }

    pub(crate) fn trash_random_hq(&mut self, by: Side, count: u16) -> Result<()> {
        let chosen = self.sample_hq(count);
        self.trash_hq_group(chosen, HqTrash::Random(by))
    }

    /// A single instruction can trash multiple HQ cards. Each copy has
    /// its own movement and disclosure, but they share one reaction window.
    pub(crate) fn trash_hq_group(&mut self, chosen: Vec<Uid>, mode: HqTrash) -> Result<()> {
        self.trash_hq_batch(
            chosen.into_iter().map(|uid| (uid, mode)).collect(),
            Vec::new(),
        )
    }

    /// A single payment can combine public and private losses, or include
    /// a forfeiture. Match one HQ loss and let its owner order it alongside
    /// every other trigger from that payment.
    pub(crate) fn trash_hq_batch(
        &mut self,
        chosen: Vec<(Uid, HqTrash)>,
        corp: Vec<crate::triggers::CorpInstruction>,
    ) -> Result<()> {
        if chosen.is_empty() {
            return Ok(());
        }
        if !chosen
            .iter()
            .all(|(uid, _)| self.corp.hand.iter().any(|p| p.uid == *uid))
        {
            return Err("Missing card in HQ");
        }
        let mut group = ReactionGroup {
            corp,
            ..ReactionGroup::default()
        };
        for (uid, mode) in chosen {
            let (owner, reveal, cause) = match mode {
                HqTrash::Private => (Side::Corp, false, TrashCause::Direct),
                HqTrash::Revealed => (Side::Corp, true, TrashCause::Direct),
                HqTrash::Cost => (Side::Corp, false, TrashCause::Cost),
                HqTrash::Random(by) => {
                    // Public access in progress is the only disclosure of a random loss.
                    let revealed = self.accessed_card() == Some(uid);
                    if let Some(p) = self.corp.hand.iter_mut().find(|card| card.uid == uid) {
                        p.faceup = revealed;
                    }
                    (by, revealed, TrashCause::Direct)
                }
            };
            let loss = Trash {
                actor: Some(owner),
                reveal,
                cause,
            };
            self.move_trashed(loss, uid, Some(&mut group), &[], &[])?;
        }
        group.queue(self, Event::CorpCardTrashedByRunner)
    }

    pub(crate) fn prevent_draw_by_trashing_rd(&mut self, source: Uid) -> Result<()> {
        let uid = self.corp.deck.first().ok_or("R&D is empty")?.uid;
        let actor = self
            .recorded_trash_actor(source, uid)?
            .unwrap_or(Side::Corp);
        self.trash_card(Some(actor), uid, false, TrashCause::PreventDraw)
    }

    /// An inspected card in HQ or R&D moves to Archives without revealing
    /// the Corp's choice to the Runner.
    pub(crate) fn trash_private_card(&mut self, uid: Uid) -> Result<()> {
        self.trash_card(Some(Side::Corp), uid, false, TrashCause::Direct)
    }

    fn trash_payment(&self, actor: Option<Side>, uid: Uid) -> Option<u8> {
        if actor == Some(Side::Runner)
            && let Some(p) = self.piece(uid)
            && p.id.card().side == Side::Corp
        {
            let n = self.trash_grip(p);
            return (!self.runner_trash_blocked(p) && usize::from(n) <= self.runner.hand.len())
                .then_some(n);
        }
        Some(0)
    }

    fn payable_trash(&mut self, actor: Option<Side>, uid: Uid) -> Result<bool> {
        let Some(n) = self.trash_payment(actor, uid) else {
            return Ok(false);
        };
        if n > 0 {
            let p = self.piece(uid).ok_or("Missing trash target")?;
            self.pay_grip_cost(n, vec![p.into()])?;
        }
        Ok(true)
    }

    pub(crate) fn trash_by(&mut self, actor: Side, uid: Uid) -> Result<()> {
        if !self.payable_trash(Some(actor), uid)? {
            return Ok(());
        }
        self.preventable_trash(actor, uid, true, None)
    }

    pub(crate) fn trash_corp_cost(&mut self, uid: Uid) -> Result<()> {
        // A cost does not reveal a hidden card. The move itself preserves
        // the visibility of faceup and rezzed cards in Archives.
        self.trash_card(Some(Side::Corp), uid, false, TrashCause::Cost)
    }

    pub(crate) fn has_heap_replacement(&self) -> bool {
        definition(self.corp.identity.id)
            .is_some_and(|d| d.modifiers.contains(&cards::Modifier::RemoveBeforeHeap))
    }

    pub(crate) fn can_replace_heap(&self) -> bool {
        let p = &self.corp.identity;
        p.used != Some(self.serial) && self.has_heap_replacement() && !self.suppressed(p.uid)
    }

    fn resolve_damage_losses(
        &mut self,
        kind: Damage,
        actor: Side,
        hit: Option<EventRef>,
        losses: Vec<Uid>,
    ) -> Result<()> {
        if !self.can_replace_heap() || losses.is_empty() {
            return self.commit_damage_losses(kind, actor, hit, &losses, None);
        }
        self.runner_state.heap_targets.extend(
            losses
                .iter()
                .map(|&uid| runner::PendingHeapTarget::new(uid, Location::Hand, hit)),
        );
        self.queue.push(effects::Task::DamageLosses {
            kind,
            actor,
            hit,
            losses,
            removed: None,
        });
        Ok(())
    }

    /// Leave a suspended batch or play to perform its own movement under
    /// the original cause. Replacement chooses only the final destination.
    pub(crate) fn replace_heap_destination(
        &mut self,
        target: runner::PendingHeapTarget,
    ) -> Result<()> {
        let runner::PendingHeapTarget {
            uid, from, parent, ..
        } = target;
        if from == Location::Hand && self.runner.hand.iter().any(|p| p.uid == uid) {
            let target = self.queue.iter_mut().rev().find_map(|task| match task {
                effects::Task::DamageLosses {
                    losses, removed, ..
                }
                | effects::Task::GripPayment { losses, removed }
                    if losses.contains(&uid) && removed.is_none() =>
                {
                    Some(removed)
                }
                _ => None,
            });
            *target.ok_or("Missing pending grip loss")? = Some(uid);
        } else if from == Location::Resolving && self.runner.resolving.iter().any(|p| p.uid == uid)
        {
            let Some(effects::Task::FinishPlay {
                owner: Side::Runner,
                source,
                remove_after,
            }) = self.queue.last_mut()
            else {
                return Err("Missing event cleanup");
            };
            if *source != uid || remove_after.is_some() {
                return Err("Unexpected event cleanup");
            }
            *remove_after = Some(cards::Removal::ReplaceTrash);
        } else {
            if !self.runner.discard.iter().any(|p| p.uid == uid)
                && !self.rig.iter().any(|p| p.uid == uid && !p.faceup)
            {
                return Err("Missing trashed card");
            }
            let mut p = self.take(uid)?;
            p.host = None;
            self.during_event(parent, |g| {
                g.place_removed(p, from, cards::Removal::ReplaceTrash)
            });
        }
        self.corp.identity.used = Some(self.serial);
        Ok(())
    }

    /// Collect physical copies, then settle the destination before executing
    /// any reactions. A card already removed by another effect is ineligible.
    pub(crate) fn settle_heap(&mut self) -> Result<bool> {
        if self.runner_state.heap_targets.is_empty() {
            return Ok(false);
        }
        if self.can_replace_heap() {
            self.runner_state.heap_targets.retain(|target| {
                let uid = target.uid;
                self.runner.discard.iter().any(|p| p.uid == uid)
                    || self.runner.hand.iter().any(|p| p.uid == uid)
                    || self.runner.resolving.iter().any(|p| p.uid == uid)
                    || self.rig.iter().any(|p| p.uid == uid && !p.faceup)
            });
            if !self.runner_state.heap_targets.is_empty() {
                self.ask(
                    Side::Corp,
                    Side::Corp,
                    self.corp.identity.uid,
                    Effect::Corp(cards::CorpEffect::ReplaceHeapTrash),
                )?;
                return Ok(true);
            }
        }
        self.runner_state.heap_targets.clear();
        Ok(false)
    }

    pub(crate) fn trash_grip_cost(&mut self, cards: &[Uid]) -> Result<()> {
        if self.can_replace_heap() {
            let start = self.runner_state.heap_targets.len();
            for (index, &uid) in cards.iter().enumerate() {
                let p = self
                    .runner
                    .hand
                    .iter()
                    .find(|p| p.uid == uid)
                    .filter(|_| !cards[..index].contains(&uid))
                    .ok_or("Invalid grip payment")?;
                if !p.created {
                    self.runner_state
                        .heap_targets
                        .push(runner::PendingHeapTarget::new(uid, Location::Hand, None));
                }
            }
            if self.runner_state.heap_targets.len() > start {
                self.queue.push(effects::Task::GripPayment {
                    losses: cards.to_vec(),
                    removed: None,
                });
                return Ok(());
            }
        }
        self.commit_grip_payment(cards, None)
    }

    pub(crate) fn commit_grip_payment(
        &mut self,
        cards: &[Uid],
        removed: Option<Uid>,
    ) -> Result<()> {
        let start = self.runner.discard.len();
        let mut movements = Vec::new();
        for &uid in cards {
            if !self.runner.hand.iter().any(|p| p.uid == uid) {
                return Err("Card left grip before payment");
            }
            let loss = Trash {
                actor: Some(Side::Runner),
                reveal: true,
                cause: TrashCause::GripBatch {
                    removed: Some(uid) == removed,
                },
            };
            let event = self.move_trashed(loss, uid, None, &[], &[])?;
            movements.push((uid, event.receipt()));
        }
        runner::trash_reactions(
            self,
            start,
            runner::TrashBatch::Cards(Some(Side::Runner), &movements),
        )?;
        // The entire payment is a single batch. A grip-dependent MU
        // limit can fall without any hardware leaving play. Resolve that
        // checkpoint before the queued reactions and paid effect.
        runner::enforce_memory(self);
        Ok(())
    }

    /// CR 1.16.1a. A trash paid as a cost cannot be prevented by an
    /// optional interrupt. It may be an additional cost or a nested cost.
    pub(crate) fn trash_as_cost(&mut self, uid: Uid) -> Result<()> {
        self.trash_revealed_cost(Side::Runner, uid)
    }

    /// CR 1.19.4. Only a paid ability whose chosen trigger cost includes
    /// the trash symbol counts as a [trash] ability. Its source can even
    /// be a hosted condition counter outside the rig.
    pub(crate) fn trash_for_ability(&mut self, source: Uid) -> Result<()> {
        self.trash_card(Some(Side::Runner), source, true, TrashCause::TrashAbility)
    }

    pub(crate) fn begin_ability_cost(
        &mut self,
        cost: trace7_cards::Cost,
    ) -> crate::resolution::Boundary {
        if matches!(cost, trace7_cards::Cost::TrashAndPay(n) if n > 0) {
            self.begin_cost_group()
        } else {
            self.before_cost()
        }
    }

    /// The additional card and the ability's source are one payment.
    /// Only the source pays [trash]. Collect all observers in one window.
    pub(crate) fn trash_for_ability_with(&mut self, source: Uid, other: Uid) -> Result<()> {
        let _ = self.begin_cost_group();
        self.trash_as_cost(other)?;
        self.trash_for_ability(source)
    }

    pub(crate) fn trash_revealed_cost(&mut self, actor: Side, uid: Uid) -> Result<()> {
        self.trash_card(Some(actor), uid, true, TrashCause::Cost)
    }

    pub fn trash(&mut self, uid: Uid) -> Result<()> {
        self.trash_card(None, uid, true, TrashCause::Direct)
    }

    /// Replacement and bulk trash do not expose an unrezzed Corp card.
    /// A trash during access instead carries its own disclosure.
    pub(crate) fn trash_installed(&mut self, actor: Option<Side>, uid: Uid) -> Result<()> {
        if !self.payable_trash(actor, uid)? {
            return Ok(());
        }
        if let Some(side) = actor {
            return self.preventable_trash(side, uid, false, None);
        }
        self.trash_card(actor, uid, false, TrashCause::Direct)
    }

    pub(crate) fn trash_corp_group(
        &mut self,
        actor: Side,
        targets: Vec<Uid>,
        reveal: bool,
    ) -> Result<()> {
        self.trash_installations(actor, targets, reveal, TrashCause::Direct)
    }

    /// Installation replacements form one Corp trash batch. Preserve the
    /// installation cause for abilities that exclude this step and keep
    /// unrezzed copies hidden in Archives.
    pub(crate) fn trash_replacements(&mut self, targets: Vec<Uid>) -> Result<()> {
        self.during_rule(crate::Rule::Install, |g| {
            g.trash_installations(Side::Corp, targets, false, TrashCause::InstallReplacement)
        })
    }

    /// A single effect trashes several installed Corp cards. Earn each local
    /// reaction separately, including those from cards lost in this batch.
    fn commit_installation_trash(
        &mut self,
        loss: Trash,
        mut targets: Vec<Uid>,
        redirects: &[trash::Redirect],
    ) -> Result<Vec<Uid>> {
        let mut group = ReactionGroup::default();
        let mut moved = Vec::new();
        // A directly targeted attachment must leave through the instruction,
        // not as a collateral consequence of its host leaving first. Process
        // descendants before their host, preserving the order of peers.
        if targets.len() > 1 {
            let limit = targets.len();
            targets.sort_by_key(|&uid| {
                let mut depth = 0;
                let mut card = self.piece(uid);
                while let Some(host) = card.and_then(|p| p.host)
                    && depth < limit
                {
                    depth += 1;
                    card = self.piece(host);
                }
                std::cmp::Reverse(depth)
            });
        }
        for uid in targets {
            if self
                .servers
                .iter()
                .any(|s| s.root.iter().chain(&s.ice).any(|p| p.uid == uid))
                && self.payable_trash(loss.actor, uid)?
                && matches!(
                    self.move_trashed(loss, uid, Some(&mut group), &[], redirects)?,
                    TrashOutcome::Trashed { .. }
                )
            {
                moved.push(uid);
            }
        }
        group.queue(self, Event::CorpCardTrashedByRunner)?;
        Ok(moved)
    }

    pub(crate) fn trash_from_subroutine(&mut self, uid: Uid, source: Uid) -> Result<()> {
        self.preventable_trash(Side::Corp, uid, true, Some(source))
    }

    fn preventable_trash(
        &mut self,
        actor: Side,
        uid: Uid,
        reveal: bool,
        firing_ice: Option<Uid>,
    ) -> Result<()> {
        if self.rig.iter().any(|p| p.uid == uid && p.faceup)
            && runner::protect::intercept(self, actor, uid, firing_ice)
        {
            return Ok(());
        }
        self.trash_after_protection(actor, uid, reveal, firing_ice)
    }

    pub(crate) fn trash_after_protection(
        &mut self,
        actor: Side,
        uid: Uid,
        reveal: bool,
        firing_ice: Option<Uid>,
    ) -> Result<()> {
        let cause = firing_ice.map_or(TrashCause::Direct, TrashCause::Subroutine);
        self.trash_card(Some(actor), uid, reveal, cause)
    }

    pub(crate) fn trash_unpreventable(&mut self, actor: Side, uid: Uid) -> Result<()> {
        self.trash_card(Some(actor), uid, true, TrashCause::Direct)
    }

    pub(crate) fn replace_programs(&mut self, targets: &[Uid]) -> Result<()> {
        if targets.is_empty() {
            return Ok(());
        }
        // Seed the batch with every explicit pick in choice order, then
        // expand each host in that same order. A selected child stays a
        // direct trash even if its host was picked first.
        let mut batch: Vec<_> = targets
            .iter()
            .copied()
            .filter(|uid| self.rig.iter().any(|p| p.uid == *uid))
            .collect();
        let direct = batch.len();
        let mut i = 0;
        while i < batch.len() {
            for child in self.hosted_losses(batch[i]) {
                if !batch.contains(&child) {
                    batch.push(child);
                }
            }
            i += 1;
        }
        let mut group = ReactionGroup::default();
        let mut movements: Vec<(Uid, Option<EventRef>)> = Vec::new();
        for (i, &uid) in batch.iter().enumerate() {
            let (actor, cause, parent) = if i < direct {
                (Some(Side::Runner), TrashCause::Direct, None)
            } else {
                let host = self.piece(uid).and_then(|p| p.host).ok_or("Missing host")?;
                let parent = movements
                    .iter()
                    .find_map(|&(id, event)| (id == host).then_some(event))
                    .ok_or("Missing host movement")?;
                (None, TrashCause::HostLost, parent)
            };
            let event = self.during_event(parent, |g| {
                let loss = Trash {
                    actor,
                    reveal: true,
                    cause,
                };
                g.move_trashed(loss, uid, Some(&mut group), &batch[i + 1..], &[])
            })?;
            movements.push((uid, event.receipt()));
        }
        if group.corp.is_empty() {
            runner::queue_after_trash(self, group.runner)
        } else {
            group.queue(self, Event::CorpCardTrashedByRunner)
        }
    }

    // The first qualifying trash consumes this ordinal even if no card was
    // watching. A damage batch may contain several matching prints.
    fn note_faction_trash(&mut self, id: PrintId) -> bool {
        let faction = &self.runner.identity.id.card().faction;
        !faction.starts_with("neutral")
            && id.card().faction == *faction
            && self.runner_state.first_faction_trash.replace(self.serial) != Some(self.serial)
    }

    fn faction_trash(&mut self, id: PrintId, cause: Option<EventRef>) -> Result<()> {
        if self.note_faction_trash(id) {
            self.during_event(cause, |g| g.trigger_rezzed_roots(Event::FirstFactionTrash))?;
        }
        Ok(())
    }

    /// R&D losses count when the Corp chooses them, including cards supplied
    /// instead of selecting enough HQ cards to resolve sabotage.
    pub(crate) fn corp_trashed_from_rd(&mut self, uid: Uid) -> Result<()> {
        if self.active == Side::Corp {
            self.first_identity_trigger(Event::FirstOwnRdTrash, Some(uid))?;
        }
        Ok(())
    }

    fn move_trashed(
        &mut self,
        loss: Trash,
        uid: Uid,
        mut local_group: Option<&mut ReactionGroup>,
        remaining: &[Uid],
        redirects: &[trash::Redirect],
    ) -> Result<TrashOutcome> {
        let Trash {
            actor,
            reveal,
            cause,
        } = loss;
        if self.trash_prevented(actor, uid) {
            return Ok(TrashOutcome::Prevented);
        }
        if let TrashCause::Subroutine(source) = cause
            && self.rig.iter().any(|p| p.uid == uid)
            && !self.spend_ice_trash(source)
        {
            return Ok(TrashOutcome::Prevented);
        }
        if cause == TrashCause::Access {
            crate::run::collect_access_trash(self, uid)?;
        }
        // The mission checkpoint belongs below the entire trash window,
        // including access-tool rewards and the later access observers.
        let reaction_depth = self.boundary();
        // A reaction may trash the copy that is still being accessed.
        // Close that access after its trash reactions, before a queued
        // encounter suspends the breach. Normal access payments have
        // already closed it, and a prevented trash never reaches here.
        let accessing = self.accessed_card() == Some(uid);
        if accessing {
            self.defer_access_end(uid);
        }
        // A replacement access may be from a different server than the run.
        // Capture its origin before the movement to Archives. Payment may
        // already have closed the decision, unlike an on-access trash effect.
        let central_access = actor == Some(Side::Runner)
            && (cause == TrashCause::Access || accessing)
            && self
                .location_before_move(uid)
                .origin(Side::Corp)
                .is_some_and(crate::run::central);
        let objective = actor.and_then(|side| self.trash_target(side, uid));
        if actor == Some(Side::Corp) && self.corp.deck.iter().any(|p| p.uid == uid) {
            self.corp_trashed_from_rd(uid)?;
        }
        if actor == Some(Side::Corp) && self.corp.hand.iter().any(|p| p.uid == uid) {
            let event = Event::CorpTrashedFromHq;
            if let Some(batch) = local_group.as_deref_mut() {
                if !std::mem::replace(&mut batch.hq_loss, true)
                    && self.matches_trigger(&self.corp.identity, event)
                {
                    batch.corp.push(crate::triggers::CorpInstruction::new(
                        self.corp.identity.uid,
                        event,
                    ));
                }
            } else {
                self.trigger(self.corp.identity.uid, event)?;
            }
        }
        if self.rig.iter().any(|p| p.uid == uid && p.faceup) {
            self.trigger(uid, Event::TrashedFromRig)?;
        }
        let grip_or_stack = self
            .runner
            .hand
            .iter()
            .chain(&self.runner.deck)
            .any(|p| p.uid == uid);
        let installed = self.installed().find(|p| p.uid == uid);
        let redirect =
            installed.and_then(|p| redirects.iter().find(|r| r.source == Source::from(p)));
        let own = installed.is_some_and(|p| p.id.card().side == Side::Runner);
        let corp_installed = installed.is_some_and(|p| p.id.card().side == Side::Corp);
        let rezzed = installed.is_some_and(|p| p.rezzed);
        let program = installed.is_some_and(|p| p.faceup && p.id.card().kind == Kind::Program);
        // Children lose their host by game rule. A replacement for a
        // directly trashed card never leaves a child on a missing host.
        let retain = installed
            .filter(|p| {
                cause != TrashCause::HostLost
                    && p.faceup
                    && own
                    && definition(p.id)
                        .is_some_and(|d| d.modifiers.contains(&cards::Modifier::TurnDownOnTrash))
                    && p.host.is_none_or(|host| {
                        self.installed().any(|q| q.uid == host)
                            && !runner::program_hosts::leaving(self, p, remaining, None)
                    })
            })
            .and_then(|p| {
                self.rig
                    .iter()
                    .position(|q| q.uid == uid)
                    .map(|i| (i, p.host))
            });
        let first_rig = actor == Some(Side::Runner)
            && installed.is_some()
            && !std::mem::replace(&mut self.runner_state.trashed_installed, true);
        let first_own = actor == Some(Side::Runner)
            && own
            && self.runner_state.trashed_own.replace(self.serial) != Some(self.serial);
        self.runner_state.trashed_program |= program;
        let tracked = self.heist.as_ref().is_some_and(|raid| raid.tracked(uid));
        // Uninstalling can restore the other face of a double-sided card.
        let trash = if self.activity.is_some() {
            self.piece(uid).map(|p| Occurrence::Trash {
                from: self.location_before_move(uid),
                payment: match cause {
                    TrashCause::TrashAbility => Some(crate::terms::CardPayment::TrashSelf),
                    TrashCause::GripBatch { .. } => Some(crate::terms::CardPayment::TrashGrip(1)),
                    TrashCause::Cost
                        if actor == Some(Side::Runner)
                            && self.runner.hand.iter().any(|p| p.uid == uid) =>
                    {
                        Some(crate::terms::CardPayment::TrashGrip(1))
                    }
                    _ => None,
                },
                card: Source::from(p),
                by: actor,
                faceup: reveal || p.faceup || p.rezzed || p.id.card().side == Side::Runner,
                prevented_draw: cause == TrashCause::PreventDraw,
                into_deck: redirect.is_some(),
            })
        } else {
            None
        };
        // Removal on uninstall replaces the destination, not the trash.
        // Keep the original trash event and all its observers.
        let redirected = matches!(cause, TrashCause::GripBatch { removed: true });
        let remove_from = (redirected
            || self.remove_on_uninstall(uid)?
            || self.piece(uid).is_some_and(|p| p.created))
        .then(|| self.location_before_move(uid));
        let replace_from = (remove_from.is_none()
            && !matches!(cause, TrashCause::GripBatch { .. })
            && self.can_replace_heap()
            && self
                .piece(uid)
                .is_some_and(|p| p.id.card().side == Side::Runner))
        .then(|| self.location_before_move(uid));
        // Replacements and game-rule removals have no player actor.
        let mut observers = Vec::new();
        let mut first_corp = false;
        if let Some(by) = actor
            && self
                .piece(uid)
                .is_some_and(|p| p.id.card().side == Side::Corp)
        {
            observers = self.corp_trash_observers(
                uid,
                by,
                local_group.as_deref_mut().map(|group| &mut group.retained),
            );
            if by == Side::Runner {
                if let Some(raid) = &mut self.heist {
                    raid.collected(Some(uid));
                }
                first_corp = !std::mem::replace(&mut self.trashed_corp_this_turn, true);
            }
        }
        // The host's departure causes the loss of its attachments. Record
        // it before moving either the host or its children.
        let movement = trash.and_then(|fact| self.record_occurrence(fact));
        if actor == Some(Side::Corp)
            && let Some(id) = self.piece(uid).map(|p| p.id)
        {
            self.faction_trash(id, movement)?;
        }
        let pending_heap = replace_from.map(|from| {
            let mut target = runner::PendingHeapTarget::new(uid, from, movement);
            if target.from == Location::Hosted {
                target.held_faceup = self
                    .hosted
                    .iter()
                    .any(|p| p.uid == uid && p.host.is_some() && p.faceup);
            } else {
                target.installation =
                    self.rig
                        .iter()
                        .enumerate()
                        .find(|(_, p)| p.uid == uid)
                        .map(|(slot, p)| {
                            Box::new(runner::Departing {
                                slot,
                                piece: p.clone(),
                            })
                        });
            }
            target
        });
        let mut p = self.during_event(movement, |g| g.detach_copy(uid, IceSlot::Vacated))?;
        self.resolved_by(movement);
        // A facedown Corp card gets a new handle when it moves to
        // Archives, even if trashing during access reveals it immediately.
        if p.id.card().side == Side::Corp && !p.faceup && !p.rezzed {
            self.rotate(&mut p);
        }
        p.faceup = reveal || p.faceup || p.rezzed || p.id.card().side == Side::Runner;
        p.rezzed = false;
        let trashed_corp = actor == Some(Side::Runner) && p.id.card().side == Side::Corp;
        let hardware =
            !grip_or_stack && actor == Some(Side::Runner) && p.id.card().kind == Kind::Hardware;
        // Grip and stack losses resolve as a single batch. Trashing a held
        // or installed event participates in the same first-event limit.
        let first_event = !grip_or_stack
            && p.id.card().kind == Kind::Event
            && !std::mem::replace(&mut self.runner_state.event_trashed, true);
        let first_equipment = !grip_or_stack
            && matches!(p.id.card().kind, Kind::Hardware | Kind::Program)
            && self.runner_state.equipment_trashed.replace(self.serial) != Some(self.serial);
        let print = p.id;
        let was_removed = remove_from.is_some();
        if let Some(from) = remove_from {
            self.during_event(movement, |g| {
                let reason = if redirected {
                    cards::Removal::ReplaceTrash
                } else {
                    cards::Removal::Cleanup
                };
                g.place_removed(p, from, reason)
            });
        } else if let Some((index, host)) = retain {
            p.faceup = false;
            p.host = host;
            self.rig.insert(index.min(self.rig.len()), p);
        } else if let Some(choice) = redirect {
            self.return_for_shuffle(p);
            let owner = self.queue.suspend();
            if let (Some(origin), Some(parent)) = (choice.origin, movement) {
                self.queue.resume_invocation(origin, parent.id);
            }
            // Announce the shuffle. Zero cards were moved from Archives.
            self.shuffle_batch(Side::Corp, crate::ShuffleBatch::Discard(0));
            self.queue.resume(owner);
        } else {
            self.discard_from(p, tracked);
        }
        if let Some(target) = pending_heap {
            self.runner_state.heap_targets.push(target);
        }
        self.during_event(movement, |g| {
            g.trash_hosted_except(uid, remaining, redirects)
        })?;
        if print.card().side == Side::Runner {
            self.check_host_capacity(print)?;
        }
        // Access trash is part of the same movement as the Corp's other
        // trash reactions. The intrinsic instruction may end the game, so
        // its position in this window matters.
        if cause == TrashCause::Access
            && !self.is_finished()
            && self
                .piece(uid)
                .is_some_and(|p| self.matches_trigger(p, Event::TrashedDuringAccess))
        {
            observers.insert(
                0,
                crate::triggers::CorpInstruction::new(uid, Event::TrashedDuringAccess),
            );
        }
        if (corp_installed || own)
            && actor == Some(Side::Runner)
            && cause != TrashCause::HostLost
            && let Some(current) = self.current(Side::Corp)
            && self.matches_trigger(current, Event::InstalledTrashedByRunner)
        {
            observers.push(crate::triggers::CorpInstruction::new(
                current.uid,
                Event::InstalledTrashedByRunner,
            ));
        }
        if rezzed
            && actor == Some(Side::Corp)
            && corp_installed
            && !matches!(cause, TrashCause::HostLost | TrashCause::InstallReplacement)
            && self.matches_trigger(&self.corp.identity, Event::TrashedOwnRezzed)
        {
            observers.push(crate::triggers::CorpInstruction::new(
                self.corp.identity.uid,
                Event::TrashedOwnRezzed,
            ));
        }
        for t in &mut observers {
            t.target = Some(crate::triggers::TriggerTarget { uid, movement });
        }
        if let Some(group) = local_group.as_deref_mut() {
            for observer in observers {
                if observer.event == Event::RunnerTrashBatchHere
                    && group
                        .corp
                        .iter()
                        .any(|t| t.source == observer.source && t.event == observer.event)
                {
                    continue;
                }
                group.corp.push(observer);
            }
        } else if matches!(cause, TrashCause::Cost | TrashCause::TrashAbility)
            && let Some(corp) = self.collecting_corp_reactions()
        {
            // Each trash has its own movement receipt inside this payment.
            corp.extend(observers);
        } else {
            self.queue_instructions(Event::CorpCardTrashedByRunner, None, observers);
        }
        if corp_installed && trashed_corp {
            self.trigger(uid, Event::InstalledTrashedByRunner)?;
        }
        let central_trash = self
            .active_run()
            .is_some_and(|r| crate::run::central(&r.server))
            && self
                .piece(uid)
                .is_some_and(|p| p.id.card().side == Side::Corp);
        let first_interference = first_corp && !self.stolen_this_turn;
        // This is an ordinary trash observer. It resolves alongside other
        // trash effects, before the later access-trash timing window.
        let first_central_access = central_access
            && trashed_corp
            && self.runner_state.central_access_trash.replace(self.serial) != Some(self.serial);
        let events = [
            first_corp.then_some(Event::FirstCorpCardTrashedByRunner),
            first_central_access.then_some(Event::FirstCentralAccessTrash),
            first_interference.then_some(Event::FirstInterference),
            first_equipment.then_some(Event::FirstEquipmentTrashed),
            first_event.then_some(Event::FirstEventTrashed),
            first_rig.then_some(Event::FirstRigTrash),
            first_own.then_some(Event::FirstTrashedOwn),
            program.then_some(Event::InstalledProgramTrashed),
            corp_installed.then_some(Event::InstalledCorpTrashed),
            central_trash.then_some(Event::CorpTrashedDuringCentralRun),
            trashed_corp.then_some(Event::RunnerTrashedCorp),
            hardware.then_some(Event::RunnerTrashedHardware),
            (cause == TrashCause::TrashAbility).then_some(Event::PaidTrash),
        ];
        // A cost observer reacts to this physical copy. First-occurrence
        // bonuses sharing the window have no selected target.
        let subject = |event| (event == Event::PaidTrash).then_some(uid);
        if let Some(group) = local_group {
            runner::collect_observers_with(self, &events, movement, subject, &mut group.runner);
        } else if own || events.iter().any(Option::is_some) {
            let mut pending = Vec::new();
            runner::collect_observers_with(self, &events, movement, subject, &mut pending);
            if own {
                runner::queue_after_trash(self, pending)?;
            } else {
                runner::queue_observers(self, pending)?;
            }
        }
        if grip_or_stack
            && !matches!(cause, TrashCause::GripBatch { .. })
            && (was_removed || self.runner.discard.last().is_some_and(|p| p.uid == uid))
        {
            runner::trash_reactions(
                self,
                self.runner.discard.len() - usize::from(!was_removed),
                runner::TrashBatch::Cards(actor, &[(uid, movement)]),
            )?;
        }
        if first_corp {
            crate::heist::systems::collected(self, false)?;
        }
        if let Some(side) = actor {
            self.trashed_objective(side, objective, movement);
        }
        Ok(TrashOutcome::Trashed {
            movement,
            reaction_depth,
        })
    }
}

// Public, one-encounter references occupy their own namespace. Keep both
// counters in journal entries so later playback can reproduce the same
// visible handle after the temporary object has gone away.
const TEMPORARY: u64 = 1 << 63;
pub(crate) fn encounter_handle(turn: u32, index: u16) -> u64 {
    TEMPORARY | (u64::from(turn) << 16) | u64::from(index)
}

impl Source {
    /// An accessed ice's public encounter copy can be named even if it
    /// entered and left play between two checkpoints. The physical card
    /// in the central server never receives this handle.
    pub fn is_encounter_copy(self) -> bool {
        self.handle & TEMPORARY != 0
    }
}
