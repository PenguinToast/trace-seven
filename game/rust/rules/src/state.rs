use super::*;
use std::sync::Arc;
use trace7_cards::behavior::{Damage, DamageReport};
use trace7_entropy::{HANDLE, handles};

#[derive(Clone, Copy, PartialEq, Eq)]
enum TrashCause {
    GripBatch,
    Direct,
    Cost,
    HostLost,
}

impl Piece {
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
            host: None,
            runner_seen: false,
            face: 0,
            faceup: id.card().kind == Kind::Identity,
            rezzed: false,
            advancement: 0,
            scored_advancement: 0,
            scored_turn: None,
            advancement_spent: false,
            credit_spent: 0,
            empty_credit_counter: false,
            power_spent: false,
            agenda: 0,
            publicity: 0,
            credits: 0,
            power: 0,
            virus: 0,
            installed: 0,
            advanced: 0,
            cannot_score: None,
            used: None,
            first_advanced: None,
        }
    }

    pub(crate) fn installs_faceup(&self) -> bool {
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
            self.power_spent = self.power == 0;
        }
        Ok(())
    }

    pub(crate) fn spend_advancement(&mut self, count: u8) -> Result<()> {
        if self.advancement < i16::from(count) {
            return Err("Insufficient advancement counters");
        }
        self.advancement -= i16::from(count);
        self.advancement_spent = self.advancement == 0;
        Ok(())
    }

    pub(crate) fn clear_advancement(&mut self) {
        self.advancement = 0;
        self.advancement_spent = false;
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

    pub(crate) fn play_taxes(&self) -> impl Iterator<Item = (crate::PrintId, i16)> + '_ {
        runner::active(self)
            .chain(self.current(Side::Corp))
            .filter(|p| !self.suppressed(p.uid))
            .flat_map(|p| {
                definition(p.id)
                    .into_iter()
                    .flat_map(|d| d.modifiers)
                    .filter_map(move |m| match *m {
                        cards::Modifier::PlayTax(n) => Some((p.id, n)),
                        _ => None,
                    })
            })
    }

    pub fn operation_cost(&self, id: PrintId) -> i16 {
        (id.card().cost.unwrap_or_default() + self.play_tax()).max(0)
    }

    pub fn play_clicks(&self, id: PrintId) -> u8 {
        let c = id.card();
        if !matches!(c.kind, Kind::Event | Kind::Operation) {
            return 1;
        }
        if c.has_subtype("double") {
            if c.kind == Kind::Event
                && runner::bonuses(self).any(|m| m == cards::Modifier::DoubleEventDiscount)
            {
                return 1;
            }
            if c.kind == Kind::Operation
                && self.played_double != Some(self.serial)
                && self.servers.iter().flat_map(|s| &s.root).any(|p| {
                    p.rezzed
                        && !self.suppressed(p.uid)
                        && definition(p.id).is_some_and(|d| {
                            d.modifiers.contains(&cards::Modifier::FirstDoubleDiscount)
                        })
                })
            {
                1
            } else {
                2
            }
        } else if c.has_subtype("triple") {
            3
        } else {
            1 + definition(id).map_or(0, |d| d.extra_play_clicks)
        }
    }
    /// Printed play restrictions apply before payment on either side.
    pub(crate) fn can_play(&self, id: PrintId) -> bool {
        self.can_play_with_clicks(id, self.play_clicks(id))
    }

    /// A play granted by a card effect charges additional clicks only.
    pub(crate) fn can_play_with_clicks(&self, id: PrintId, clicks: u8) -> bool {
        if id.card().side == Side::Runner
            && id.card().has_subtype("current")
            && self.corp_sources().any(|p| {
                definition(p.id)
                    .is_some_and(|d| d.modifiers.contains(&cards::Modifier::BlockRunnerCurrent))
            })
        {
            return false;
        }
        self.player(id.card().side).clicks >= clicks
            && definition(id).is_some_and(|d| self.unmet_requirement(d).is_none())
    }

    pub(crate) fn installed_hardware_or_programs(&self) -> impl Iterator<Item = &Piece> {
        self.rig
            .iter()
            .filter(|p| p.faceup && matches!(p.id.card().kind, Kind::Hardware | Kind::Program))
    }

    pub(crate) fn all_centrals(&self) -> bool {
        ["hq", "rd", "archives"]
            .iter()
            .all(|id| self.successful.servers().iter().any(|server| server == id))
    }

    /// The order of printed restrictions determines which failure to display.
    pub fn unmet_requirement(&self, d: &cards::Definition) -> Option<cards::Condition> {
        use cards::Condition;
        d.requires.iter().copied().find(|c| !match *c {
            Condition::BadPublicity => self.effective_bad_pub() > 0,
            Condition::StoleThisTurn => self.stolen_this_turn,
            Condition::ScoredThisTurn => self.scored_this_turn,
            Condition::NoScoreLastTurn => !self.runner_state.last_corp_score,
            Condition::InstalledSubtype(subtype, _) => self
                .rig
                .iter()
                .any(|p| p.faceup && p.id.card().has_subtype(subtype)),
            Condition::FacedownAgenda => {
                crate::corp_extra::conditions::targets(self, cards::condition::Host::FacedownAgenda)
                    .next()
                    .is_some()
            }
            Condition::NoLockdown => self.lockdown().is_none(),
            Condition::CanForfeit => !self.corp.scored.is_empty(),
            Condition::CanForfeitOrReplace => {
                !self.corp.scored.is_empty() || self.forfeit_substitutes().next().is_some()
            }
            Condition::ResourceInstalledLastTurn => self
                .runner_state
                .installed_resource
                .is_some_and(|turn| turn.checked_add(1) == Some(self.serial)),
            Condition::AccessedLastTurn => self
                .accessed_turn
                .is_some_and(|turn| turn.checked_add(1) == Some(self.serial)),
            Condition::StoleLastTurn(_) => self.stolen_last_turn,
            Condition::FirstAction => !self.acted,
            Condition::AllCentrals | Condition::EachCentral => self.all_centrals(),
            Condition::OtherCardInHq => self.corp.hand.len() >= 2,
            Condition::OtherCardsInHq(n, _) => self.corp.hand.len() > usize::from(n),
            Condition::AfterFirstTurn => self.turn >= 2,
            Condition::NoSuccessLastTurn => !self.successful_last_turn,
            Condition::OtherCardsInGrip(n, _) => self.runner.hand.len() > usize::from(n),
            Condition::TrashInstalledCards(n) => self.rig.len() >= usize::from(n),
            Condition::TrashInstalled(kind, _) => self
                .rig
                .iter()
                .any(|p| p.faceup && p.id.card().kind == kind),
            Condition::ProgramGainedVirus => self
                .rig
                .iter()
                .any(|p| self.runner_state.gained_virus.contains(&p.uid)),
            Condition::DamageCostAllowed => !self.damage_cost_blocked(),
            Condition::SuccessfulRun => !self.successful.servers().is_empty(),
            Condition::SuccessfulHq => self
                .successful
                .servers()
                .iter()
                .any(|server| server == "hq"),
            Condition::InstalledKind(kind) => self.pay_targets(kind).next().is_some(),
            Condition::HardwareOrProgramInstalled => {
                self.installed_hardware_or_programs().next().is_some()
            }
            Condition::Threat(n) => self.runner.points.max(self.corp.points) >= n.into(),
            Condition::RunnerTagged => self.is_tagged(),
            Condition::AnyCentral(_) => self
                .successful
                .servers()
                .iter()
                .any(|s| crate::run::central(s)),
            Condition::MinimumLink(n, _) => runner::link(self) >= n,
            Condition::MinimumTags(n, _) => self.effective_tags() >= n,
            Condition::InterferenceLastTurn => self.interference_last_turn,
            Condition::SuccessfulLastTurn => self.successful_last_turn,
            Condition::CreditsBelow(n) => self.corp.credits < n,
            Condition::RunnerCreditsAtLeast(n, _) => self.runner.credits >= n,
            Condition::RunnerHadTurn(_) => self.serial > 1,
            Condition::NoSuccessfulHqLastTurn(_) => !self
                .successful_servers_last_turn
                .servers()
                .iter()
                .any(|s| s == "hq"),
            Condition::RunnerScored => !self.runner.scored.is_empty(),
            Condition::RunnerCreditsBelow(n, _) => self.runner.credits < n,
            Condition::RemovableTag => self.runner.tags > 0,
            Condition::TrashedCorpLastTurn => self.trashed_corp_last_turn,
            Condition::TargetAvailable => d
                .target()
                .is_some_and(|t| corp_extra::selection::has_play_target(self, t)),
            Condition::TrashedDuringAccessLastTurn => self
                .runner_state
                .access_trash
                .is_some_and(|serial| serial.checked_add(1) == Some(self.serial)),
            Condition::RanLastTurn(_) => self.ran_last_turn,
            Condition::UnsuccessfulLastTurn => self
                .failed_run
                .is_some_and(|serial| serial.checked_add(1) == Some(self.serial)),
            Condition::RunnerPoints(n) => self.runner.points >= n.into(),
        })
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
        let mut g = Self::inventory(seed, decks, 5)?;
        g.begin_recording();
        g.start_rule(Rule::Setup);
        g.deal_opening(scenario)
    }

    fn deal_opening(mut self, scenario: Option<(mission::Mission, setup::Setup)>) -> Result<Self> {
        let g = &mut self;
        if let Some((mission, setup)) = scenario {
            g.mission = Some(mission);
            setup.deal(g)?;
        } else {
            g.queue
                .push(crate::effects::Task::OpeningDeck(Side::Runner));
            g.queue.push(crate::effects::Task::OpeningDeck(Side::Corp));
            g.settle()?;
        }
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
            different_action: false,
            secret_server: None,
            secret_face: None,
            repeats: corp
                .copies
                .iter()
                .chain(std::iter::once(&corp.identity))
                .any(|id| cards::effects(*id, Event::CorpAction).next().is_some())
                .then(Vec::new),
            installed_hq: false,
            installed_roots: Vec::new(),
            advanced_roots: Vec::new(),
            removed_tag: false,
            agenda_op_credit: false,
            corp_income: false,
            psi_played: false,
            installed_ice: false,
            added_archives: false,
            blocked_breaks: Vec::new(),
            corp: Player::registered(Side::Corp, corp, &mut next, min_size)?,
            runner: Player::registered(Side::Runner, runner, &mut next, min_size)?,
            formats,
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
            flipped_archives: Vec::new(),
            named_cards: Vec::new(),
            chosen_type: None,
            deferred_derezzes: Vec::new(),
            locked_until_corp: Vec::new(),
            manual_windows: [false; 2],
            run_timing: None,
            manual_funding: [false; 2],
            funding: None,
            prevention: None,
            run: None,
            winner: None,
            reason: None,
            bad_pub: 0,
            current: None,
            drew_corp: false,
            runner_point_tax: None,
            draw_batch: None,
            draw_replacements: Vec::new(),
            played_double: None,
            scored_points: 0,
            received_tag: false,
            next_clicks: 0,
            bioroid_lock: None,
            scoring_blocked: false,
            advance_blocked: false,
            skip_discard: false,
            ran: Default::default(),
            breached: Vec::new(),
            successful: Default::default(),
            successful_last_turn: false,
            successful_servers_last_turn: Default::default(),
            ran_last_turn: false,
            stolen_last_turn: false,
            acted: false,
            traced: false,
            failed_run: None,
            accessed_turn: None,
            scored_this_turn: false,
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
            generation: 0,
            chance: Some(Chance::new(seed)),
            handles: Arc::new(Handles(seed.as_bytes().to_vec())),
            next_handle: u64::from(next),
            prompt: None,
            queue: Default::default(),
            turn_order: None,
            runner_turn_order: None,
            passed: false,
            turn_passes: Default::default(),
            response_pass: None,
            start_interrupted: false,
            start_smart: None,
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
        if self.formats != formats
            || self.random_index > 9_007_199_254_740_991
            || self.pool_version > trace7_catalog::CURRENT_CARD_POOL
            || self.pool_version == 0
        {
            return Err("Unsupported rules checkpoint");
        }
        self.chance = Some(Chance::resume(seed.as_bytes(), self.random_index));
        self.handles = Arc::new(Handles(seed.as_bytes().to_vec()));
        Ok(())
    }

    /// Validate the active continuation only when resuming play. A historical
    /// view needs the original handle key but never generates legal moves.
    pub fn bind(&mut self, seed: &str, formats: [&str; 2]) -> Result<()> {
        self.bind_recording(seed, formats)?;
        self.validate_start_answer()?;
        if let Some(prompt) = self.prompt {
            match prompt.effect {
                Effect::Resolve(event) => {
                    self.decision_for(prompt.source, event)?;
                }
                Effect::Corp(cards::CorpEffect::Orders(cards::Orders::ChooseAmount))
                    if self.side != Side::Corp
                        || prompt.owner != Side::Corp
                        || corp_extra::orders::amount(self, prompt.source).is_none() =>
                {
                    return Err("Invalid amount decision");
                }
                Effect::Order(_) if self.trigger_order().len() < 2 => {
                    return Err("Missing simultaneous abilities");
                }
                _ => {}
            }
        }
        Ok(())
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
    pub fn server(&self, id: &str) -> Option<&Server> {
        self.servers.iter().find(|s| s.id == id)
    }
    pub fn server_mut(&mut self, id: &str) -> Option<&mut Server> {
        self.servers.iter_mut().find(|s| s.id == id)
    }
    /// Printed target lists follow each server from ice to root. This
    /// differs from the internal walk used for UID lookups.
    pub(crate) fn corp_targets(&self) -> impl Iterator<Item = &Piece> {
        self.servers
            .iter()
            .flat_map(|s| s.ice.iter().chain(&s.root))
    }

    pub fn installed(&self) -> impl Iterator<Item = &Piece> {
        self.rig.iter().chain(
            self.servers
                .iter()
                .flat_map(|s| s.root.iter().chain(&s.ice)),
        )
    }
    pub fn piece(&self, uid: Uid) -> Option<&Piece> {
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
            .find(|p| p.uid == uid)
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
        let p = self.piece_mut(uid).ok_or("Missing power target")?;
        p.spend_power(count)?;
        let (card, remaining) = (Source::from(&*p), p.power);
        self.record_counter(card, CounterKind::Power, -i16::from(count), remaining);
        Ok(())
    }

    pub fn handle(&self, card: &Piece) -> String {
        self.public_handle(card.handle)
    }
    pub(crate) fn public_handle(&self, handle: u64) -> String {
        if handle & TEMPORARY != 0 {
            let turn = (handle ^ TEMPORARY) >> 16;
            let index = handle & u64::from(u16::MAX);
            return format!("encounter-{turn}-{index}");
        }
        let mut out = [0; HANDLE];
        handles(&self.handles.0, handle, &mut out);
        String::from_utf8(out.to_vec()).expect("base64 handle")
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
        let rng = self.chance.as_mut().expect("bound position");
        let result = rng.random(n);
        self.random_index = rng.counter();
        result
    }
    pub fn shuffle(&mut self, seat: Side) {
        let mut deck = std::mem::take(&mut self.player_mut(seat).deck);
        let rng = self.chance.as_mut().expect("bound position");
        rng.shuffle(&mut deck);
        self.random_index = rng.counter();
        for card in &mut deck {
            self.rotate(card);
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
        self.return_and_shuffle(seat, keep);
    }

    pub(crate) fn shuffle_hand_back(&mut self, seat: Side) {
        self.return_and_shuffle(seat, 0);
    }
    fn return_and_shuffle(&mut self, seat: Side, fixed: usize) {
        let mut hand = self.player_mut(seat).hand.split_off(fixed);
        if hand.iter().any(|p| p.created) {
            let (removed, retained): (Vec<_>, Vec<_>) = hand.into_iter().partition(|p| p.created);
            self.player_mut(seat).removed.extend(removed);
            hand = retained;
        }
        self.next_handle += hand.len() as u64;
        self.player_mut(seat)
            .deck
            .splice(0..0, hand.into_iter().rev());
        self.shuffle(seat);
    }
    /// Opening-stack abilities resolve on the shuffled deck before drawing.
    /// Mulligans only repeat the normal deal, never the identity setup.
    pub(crate) fn open_stack(&mut self, seat: Side) -> Result<()> {
        self.return_and_shuffle(seat, self.kept_opening(seat));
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
                    trace7_cards::Orders::DestinationFor { source: identity },
                )),
            );
        }
        self.trigger_on(identity, Event::OpeningStack, Some(identity))
    }

    pub(crate) fn deal(&mut self, seat: Side) -> Result<()> {
        let fixed = self.kept_opening(seat);
        self.return_and_shuffle(seat, fixed);
        let opening = self.opening_size(seat);
        self.draw(seat, opening - fixed)
    }

    pub(crate) fn trash_hand(&mut self, seat: Side) -> Result<()> {
        let hand = std::mem::take(&mut self.player_mut(seat).hand);
        self.runner_state.check_grip |= seat == Side::Runner && !hand.is_empty();
        self.trash_hand_batch(seat, hand)
    }

    pub(crate) fn trash_hand_batch(&mut self, seat: Side, mut hand: Vec<Piece>) -> Result<()> {
        for p in &hand {
            self.record_occurrence(Occurrence::Trash {
                from: crate::Location::Hand,
                card: Source::from(p),
                by: seat,
            });
        }
        if seat.is_corp() {
            for p in &mut hand {
                p.faceup = false;
                self.rotate(p);
            }
            if !hand.is_empty() {
                self.trigger(self.corp.identity.uid, Event::CorpTrashedFromHq)?;
            }
            self.corp.discard.append(&mut hand);
            Ok(())
        } else {
            // Simultaneous trash effects resolve only after the entire grip
            // has reached the heap, in its original order.
            let start = self.runner.discard.len();
            for p in &mut hand {
                p.faceup = true;
            }
            for card in hand {
                self.discard_card(card);
            }
            runner::trashed(self, start)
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
            && let Some(source) = self
                .rig
                .iter()
                .find(|p| {
                    p.faceup
                        && definition(p.id).is_some_and(|d| {
                            d.modifiers.contains(&cards::Modifier::FilterFirstDraw)
                        })
                })
                .map(|p| p.uid)
        {
            let n = u16::try_from(count).map_err(|_| "Draw limit")?;
            let effect = if shared {
                Effect::BottomBeforeSharedDraw(n)
            } else {
                Effect::BottomBeforeDraw(n)
            };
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
        if self.corp.deck.len() < count.saturating_add(self.first_draw_bonus(count)) {
            self.win(Side::Runner, "exhaustion");
            return Ok(());
        }
        self.draw_into_hand(self.active, count)?;
        self.draw_into_hand(self.active.other(), count)
    }

    pub(crate) fn draw_into_hand(&mut self, seat: Side, count: usize) -> Result<()> {
        let extra = if seat.is_corp() {
            self.first_draw_bonus(count)
        } else {
            0
        };
        let count = count.saturating_add(extra);
        if seat.is_corp() && self.corp.deck.len() < count {
            self.win(Side::Runner, "exhaustion");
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
        if n > 0 {
            self.record_occurrence(Occurrence::Draw {
                side: seat,
                count: n as u64,
            });
        }
        let next = self.next_handle;
        self.next_handle += n as u64;
        // Capture the actual draw after filters and draw limits, before
        // any reaction can draw another card or move one of this batch.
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
            if self.active != Side::Corp {
                self.trigger_rezzed_roots(Event::FirstCorpDraw)?;
            }
        }
        let p = self.player_mut(seat);
        for (i, mut piece) in p.deck.drain(..n).enumerate() {
            piece.handle = next + i as u64;
            p.hand.push(piece);
        }
        if n > 0 && self.serial > 0 {
            let event = if seat == Side::Corp {
                Event::CorpCardDrawn
            } else {
                Event::RunnerCardDrawn
            };
            let runner_observers =
                crate::runner::active(self).any(|p| self.matches_trigger(p, event));
            let roots: Vec<_> = self
                .servers
                .iter()
                .flat_map(|s| &s.root)
                .filter(|p| p.rezzed && self.matches_trigger(p, event))
                .map(|p| p.uid)
                .collect();
            if runner_observers || !roots.is_empty() {
                // The work stack resolves in draw order. Keep physical copies
                // distinct and re-check eligibility when each one is offered.
                let end = self.player(seat).hand.len();
                for index in ((end - n)..end).rev() {
                    let uid = self.player(seat).hand[index].uid;
                    if runner_observers && self.active == Side::Corp {
                        crate::runner::notify_on(self, event, Some(uid))?;
                    }
                    if !roots.is_empty() {
                        let drawn = self.player(seat).hand[index].id;
                        let sources = roots
                            .iter()
                            .copied()
                            .filter(|&source| {
                                let Some(p) = self.piece(source) else {
                                    return false;
                                };
                                cards::effects_on(p.id, event, Some(uid), Some(drawn))
                                    .next()
                                    .is_some()
                            })
                            .collect();
                        self.order_triggers_on(event, Some(uid), sources, Vec::new())?;
                    }
                    if runner_observers && self.active == Side::Runner {
                        crate::runner::notify_on(self, event, Some(uid))?;
                    }
                }
            }
        }
        // The active side reacts first. In particular, a card returned
        // from HQ to R&D no longer permits a reveal by a later observer.
        if extra > 0 && self.active == Side::Corp {
            self.trigger_rezzed_roots(Event::FirstCorpDraw)?;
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
                    self.order_triggers(event, sources, Vec::new())?;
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
    }

    pub(crate) fn card_income(
        &mut self,
        source: Uid,
        side: Side,
        amount: i16,
        pool: Pool,
    ) -> Result<()> {
        self.income(side, amount, pool)?;
        if side == Side::Corp && amount > 0 {
            self.after_card_income(source)?;
        }
        Ok(())
    }

    /// A second card can gain credits while a subroutine, payment or trace
    /// is resolving. Give its reward its own journal entry under that event.
    pub(crate) fn income_from(&mut self, source: Uid, amount: i16) -> Result<()> {
        let p = self.piece(source).ok_or("Missing income source")?;
        let before = self.corp.credits;
        self.modifier_income(crate::Source::from(p), amount);
        if self.corp.credits > before {
            self.after_card_income(source)?;
        }
        Ok(())
    }

    fn after_card_income(&mut self, source: Uid) -> Result<()> {
        self.corp_income = true;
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
        self.income(side, amount, Pool::Credits)
    }

    fn income(&mut self, side: Side, amount: i16, pool: Pool) -> Result<()> {
        if amount < 0 {
            self.lose_credits(side, amount.saturating_neg());
            return Ok(());
        }
        let credits = &mut self.player_mut(side).credits;
        *credits = credits.checked_add(amount).ok_or("Credit limit")?;
        self.record_income(side, pool, amount);
        Ok(())
    }

    /// Loss, unlike payment, is limited to the credits on hand.
    /// Once per demand, independent of how many accounts funded it. A run
    /// suspended for a separate access or already ending no longer qualifies.
    pub(crate) fn corp_demand(&mut self, price: i16) {
        if price > 0
            && self
                .run
                .as_ref()
                .is_some_and(|r| !r.off_run() && r.phase != crate::run::Window::RunEnd)
        {
            self.reward_corp_modifier(|m| match m {
                cards::Modifier::DemandIncome(n) => Some(n),
                _ => None,
            });
        }
    }

    pub(crate) fn lose_to_corp(&mut self, amount: i16) -> i16 {
        let lost = self.lose_credits(Side::Runner, amount);
        self.corp_demand(lost);
        lost
    }

    pub(crate) fn reveal_by_corp(&mut self, print: PrintId) {
        self.revealed.push(print);
        self.first_corp_reveal();
    }

    pub(crate) fn reveal_grip_by_corp(&mut self) {
        if !self.runner.hand.is_empty() {
            self.revealed.extend(self.runner.hand.iter().map(|p| p.id));
            self.first_corp_reveal();
        }
    }

    pub(crate) fn reveal_hq(&mut self) {
        if !self.corp.hand.is_empty() {
            self.revealed.extend(self.corp.hand.iter().map(|p| p.id));
            self.first_corp_reveal();
        }
    }

    pub(crate) fn reveal_rd(&mut self, count: usize) {
        if count > 0 && !self.corp.deck.is_empty() {
            self.revealed
                .extend(self.corp.deck.iter().take(count).map(|p| p.id));
            self.first_corp_reveal();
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
        let credits = &mut self.player_mut(side).credits;
        let lost = amount.clamp(0, *credits);
        *credits -= lost;
        self.record_gain(side, -lost);
        if side == Side::Runner && lost > 0 && self.runner.credits == 0 {
            runner::emptied_pool(self);
        }
        // A loss is a single occurrence even when all credits are lost.
        // Normal payments never pass through this path.
        if side == Side::Corp && lost > 0 {
            let reward: i16 = runner::bonuses(self)
                .filter_map(|m| match m {
                    cards::Modifier::CorpLossReward(n) => Some(n),
                    _ => None,
                })
                .sum();
            if reward > 0 {
                let received = reward.min(i16::MAX - self.runner.credits);
                self.runner.credits += received;
                self.record_gain(Side::Runner, received);
            }
        }
        lost
    }

    pub fn pay(&mut self, side: Side, cost: i16) -> Result<()> {
        let p = self.player_mut(side);
        if cost < 0 || cost > p.credits {
            return Err("Insufficient credits");
        }
        p.credits -= cost;
        self.record_payment(side, Pool::Credits, cost);
        if side == Side::Runner && cost > 0 && self.runner.credits == 0 {
            runner::emptied_pool(self);
        }
        Ok(())
    }
    pub fn spend(&mut self, side: Side, clicks: u8) -> Result<()> {
        let p = self.player_mut(side);
        p.clicks = p.clicks.checked_sub(clicks).ok_or("Insufficient clicks")?;
        if side == Side::Runner && clicks > 0 {
            self.after_run_click_loss(clicks)?;
            if self.runner_state.first_click_spent.replace(self.serial) != Some(self.serial) {
                let income: Vec<_> = self
                    .corp_sources()
                    .filter_map(|p| {
                        definition(p.id)?.modifiers.iter().find_map(|m| match m {
                            cards::Modifier::FirstClickIncome(amount) => Some((p.uid, *amount)),
                            _ => None,
                        })
                    })
                    .collect();
                for (uid, amount) in income {
                    self.income_from(uid, amount)?;
                    if self.phase == Phase::Action {
                        self.runner_state.action_income.push(uid);
                    }
                }
            }
        }
        // Paying a click before the action phase also precludes Priority
        // cards. A lost click is not a payment and does not enter here.
        if self.active == side && clicks > 0 {
            self.acted = true;
        }
        Ok(())
    }
    pub(crate) fn lose_clicks(&mut self, side: Side, n: u8) -> Result<()> {
        let old = self.player(side).clicks;
        self.player_mut(side).clicks = old.saturating_sub(n);
        if side == Side::Runner && old > 0 && n > 0 {
            self.after_run_click_loss(old.min(n))?;
            self.runner_state.click_losses = self.runner_state.click_losses.saturating_add(1);
            if runner::genetics(self, self.runner_state.click_losses) {
                let refunds: Vec<_> = runner::bonuses(self)
                    .filter_map(|m| match m {
                        cards::Modifier::RefundLostClicks(n) => Some(n),
                        _ => None,
                    })
                    .collect();
                for refund in refunds {
                    self.gain_clicks(side, refund)?;
                }
            }
        }
        Ok(())
    }

    fn after_run_click_loss(&mut self, count: u8) -> Result<()> {
        let Some(r) = self
            .run
            .as_mut()
            .filter(|r| r.phase != crate::run::Window::RunEnd)
        else {
            return Ok(());
        };
        r.click_lost = r.click_lost.saturating_add(count);
        if self.runner_state.lost_click_in_run.replace(self.serial) != Some(self.serial) {
            self.trigger(self.corp.identity.uid, crate::Event::FirstRunClickLost)?;
        }
        if self
            .run_modifiers()
            .any(|m| m == trace7_cards::Modifier::LoseCreditsOnRunClick)
        {
            self.lose_to_corp(self.runner.credits);
        }
        Ok(())
    }

    pub(crate) fn run_click_gains(&self) -> u8 {
        self.runner_state
            .run_clicks
            .filter(|&(turn, _)| turn == self.serial)
            .map_or(0, |(_, n)| n)
    }
    pub(crate) fn gain_clicks(&mut self, side: Side, count: u8) -> Result<()> {
        let player = self.player_mut(side);
        player.clicks = player.clicks.checked_add(count).ok_or("Click limit")?;
        // A multi-click grant counts once, across all runs this turn.
        if side == Side::Runner
            && count > 0
            && self.run.as_ref().is_some_and(|r| {
                !r.single_access && !r.off_run() && r.phase != crate::run::Window::RunEnd
            })
        {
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

    pub fn win(&mut self, side: Side, reason: &str) {
        if self.winner.is_some() {
            return;
        }
        let (side, reason) = match self.objective.as_ref() {
            Some(target) if target.solver == side && !target.accepts(reason) => {
                (side.other(), "wrongGoal")
            }
            _ => (side, reason),
        };
        if self.heist.is_some() && side == Side::Runner {
            self.winning_raid_breach();
        }
        self.side = side;
        self.winner = Some(side);
        self.reason = Some(reason.to_string());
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

    pub(crate) fn suffer_damage(&mut self, amount: usize, kind: Damage) -> Result<DamageReport> {
        self.suffer_damage_with(amount, kind, &[])
    }

    pub(crate) fn suffer_damage_with(
        &mut self,
        amount: usize,
        kind: Damage,
        selected: &[Uid],
    ) -> Result<DamageReport> {
        let core = kind == Damage::Core;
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
                self.record_occurrence(Occurrence::Damage {
                    kind,
                    amount,
                    lethal: true,
                    lost: Vec::new(),
                });
                self.win(Side::Corp, "flatline");
                return Ok(report);
            }
            self.runner.hand.len()
        } else {
            amount
        };
        if core {
            self.runner.core = self
                .runner
                .core
                .saturating_add(u8::try_from(amount).unwrap_or(u8::MAX));
        }
        let start = self.runner.discard.len();
        for index in 0..amount {
            let i = if let Some(uid) = selected.get(index) {
                self.runner
                    .hand
                    .iter()
                    .position(|p| p.uid == *uid)
                    .ok_or("Missing damage selection")?
            } else {
                self.random(self.runner.hand.len())
            };
            let mut p = self.runner.hand.remove(i);
            self.runner_state.check_grip |= self.runner.hand.is_empty();
            report.trashed.push(p.id);
            p.faceup = true;
            self.runner.discard.push(p);
        }
        if self.activity.is_some() {
            let lost = self.runner.discard[start..]
                .iter()
                .map(Source::from)
                .collect();
            self.record_occurrence(Occurrence::Damage {
                kind,
                amount,
                lethal: false,
                lost,
            });
        }
        if amount > 0 {
            runner::trash_reactions(self, start, Some(kind))?;
        }
        Ok(report)
    }
    pub(crate) fn take(&mut self, uid: Uid) -> Result<Piece> {
        // Moving a temporary copy cancels its end-of-turn removal, including
        // when the same UID is reinstalled later in this turn.
        self.runner_state.expiring_installs.retain(|&id| id != uid);
        self.prefix_order.retain(|&p| p != uid);
        self.rez_marks
            .retain(|&(source, target)| source != uid && target != uid);
        self.ice_types.retain(|&(source, _)| source != uid);
        if let Some(run) = &mut self.run {
            run.trash_on_end.retain(|&id| id != uid);
            run.ice_boosts.retain(|(_, _, target, _)| *target != uid);
            run.ice_strength.retain(|&(ice, _)| ice != uid);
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
        if runner
            .hand
            .iter()
            .any(|p| p.uid == uid && matches!(p.id.card().kind, Kind::Program | Kind::Hardware))
        {
            self.runner_state.from_grip = Some(uid);
        }
        let mut zones = [
            rig,
            hosted,
            &mut corp.hand,
            &mut runner.hand,
            &mut corp.deck,
            &mut runner.deck,
            &mut corp.resolving,
            &mut runner.resolving,
            &mut corp.discard,
            &mut runner.discard,
        ]
        .into_iter()
        .chain(servers.iter_mut().flat_map(|s| [&mut s.root, &mut s.ice]));
        let mut p = zones
            .find_map(|zone| {
                zone.iter()
                    .position(|p| p.uid == uid)
                    .map(|i| zone.remove(i))
            })
            .ok_or("Missing physical copy")?;
        // All exits from play restore the deck's front print. A flip in
        // place never calls take, so counters and attachment survive it.
        if let Some(front) = definition(p.id).and_then(|d| {
            d.modifiers.iter().find_map(|m| match m {
                cards::Modifier::FrontPrint(name) => Some(*name),
                _ => None,
            })
        }) {
            p.id = trace7_catalog::id(front).map_err(|_| "Missing front print")?;
        }
        // A previously blocked victory is checked after the entire move,
        // including a return to the grip or a removal from the game.
        if p.faceup
            && corp.points > 0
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
        Ok(p)
    }
    pub(crate) fn trash_hosted(&mut self, uid: Uid) -> Result<()> {
        while let Some(child) = self
            .rig
            .iter()
            .chain(&self.hosted)
            .chain(self.servers.iter().flat_map(|s| &s.root))
            .find(|p| p.host == Some(uid))
            .map(|p| p.uid)
        {
            self.trash_card(None, child, true, TrashCause::HostLost)?;
        }
        Ok(())
    }

    /// Uninstalling and trashing both remove counters and recursively
    /// trash hosted cards, but only trashing sends the card to discard.
    pub(crate) fn detach(&mut self, uid: Uid) -> Result<Piece> {
        if self.run.as_ref().is_some_and(|r| r.ice == Some(uid))
            && self.piece(uid).is_some_and(|p| self.advancement(p) > 0)
            && let Some(run) = self.run.as_mut()
        {
            run.advanced_before_removal = Some(uid);
        }
        let mut p = self.take(uid)?;
        self.trash_hosted(uid)?;
        p.runner_seen = false;
        // A vanished target leaves a consumed choice. Reinstalling the same
        // piece does not restore the link to its prior instance.
        self.runner_state
            .designated
            .retain(|(source, _)| *source != uid);
        self.runner_state
            .server_uses
            .retain(|(source, ..)| *source != uid);
        self.runner_state
            .chosen_breach
            .retain(|(source, ..)| *source != uid);
        self.runner_state
            .declarations
            .retain(|(program, _)| *program != uid);
        self.runner_state
            .run_targets
            .retain(|(uid0, _)| *uid0 != uid);
        self.runner_state.painted.retain(|(ice, _)| *ice != uid);
        self.runner_state
            .extra_rez
            .retain(|&(target, _, _)| target != uid);
        self.runner_state.muted.retain(|&(target, _)| target != uid);
        self.runner_state.primary_types.retain(|&ice| ice != uid);
        self.runner_state.no_rez.retain(|&target| target != uid);
        self.runner_state.no_access.retain(|&target| target != uid);
        self.runner_state
            .rez_observers
            .retain(|&(_, ice)| ice != uid);
        self.runner_state.gained_virus.retain(|&id| id != uid);
        self.runner_state.marked_ice.retain_mut(|(source, target)| {
            if *target == Some(uid) {
                *target = None;
            }
            *source != uid
        });
        self.runner_state
            .turn_pump
            .retain(|&(target, _)| target != uid);
        if let Some(run) = self.run.as_mut() {
            run.retained_boosts.retain(|&(p, _)| p != uid);
        }
        if let Some(host) = p.host {
            self.expire_pump(host);
        }
        p.host = None;
        p.credits = 0;
        p.credit_spent = 0;
        p.empty_credit_counter = false;
        p.power_spent = false;
        p.clear_advancement();
        p.scored_advancement = 0;
        p.scored_turn = None;
        p.agenda = 0;
        p.publicity = 0;
        p.power = 0;
        p.virus = 0;
        p.installed = 0;
        p.advanced = 0;
        self.locked_until_corp.retain(|lock| lock.target != p.uid);
        p.cannot_score = None;
        p.used = None;
        p.first_advanced = None;
        Ok(p)
    }

    /// A faceup card can replace its destination when it leaves the rig.
    /// Trash from grip/stack never qualifies, even for the same design.
    pub(crate) fn leave_play(&mut self, uid: Uid) -> Result<Option<Piece>> {
        self.power_boosts.retain(|&(target, _)| target != uid);
        self.runner_state
            .turn_strength
            .retain(|&(target, _)| target != uid);
        let remove = self.rig.iter().any(|p| {
            p.uid == uid
                && p.faceup
                && definition(p.id)
                    .is_some_and(|d| d.modifiers.contains(&cards::Modifier::RemoveOnUninstall))
        });
        let mut p = self.detach(uid)?;
        if remove {
            p.rezzed = false;
            self.runner.removed.push(p);
            return Ok(None);
        }
        Ok(Some(p))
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
        if let Some(mut p) = self.leave_play(uid)? {
            self.rotate(&mut p);
            p.faceup = false;
            p.rezzed = false;
            self.player_mut(p.id.card().side).hand.push(p);
        }
        Ok(price)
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

    pub(crate) fn trash_random_hq(&mut self, by: Side, count: u16) -> Result<()> {
        for uid in self.sample_hq(count) {
            // A public access in progress is the only disclosure of an HQ loss.
            let revealed = self.accessed_card() == Some(uid);
            if let Some(p) = self.corp.hand.iter_mut().find(|card| card.uid == uid) {
                p.faceup = revealed;
            }
            self.trash_card(Some(by), uid, revealed, TrashCause::Direct)?;
        }
        Ok(())
    }

    pub(crate) fn trash_from_hq(&mut self, uid: Uid) -> Result<()> {
        self.trash_card(Some(Side::Corp), uid, false, TrashCause::Direct)
    }

    pub(crate) fn trash_accessed(&mut self, uid: Uid) -> Result<()> {
        self.trash_card(Some(Side::Runner), uid, true, TrashCause::Direct)?;
        if self.corp.discard.iter().any(|p| p.uid == uid) {
            self.trigger(uid, Event::TrashedDuringAccess)?;
        }
        Ok(())
    }

    fn payable_trash(&mut self, actor: Option<Side>, uid: Uid) -> Result<bool> {
        if actor == Some(Side::Runner)
            && let Some(p) = self.piece(uid)
            && p.id.card().side == Side::Corp
        {
            if self.runner_trash_blocked(p) {
                return Ok(false);
            }
            let n = self.trash_grip(p);
            if usize::from(n) > self.runner.hand.len() {
                return Ok(false);
            }
            self.return_random_grip(n)?;
        }
        Ok(true)
    }

    pub(crate) fn trash_by(&mut self, actor: Side, uid: Uid) -> Result<()> {
        if !self.payable_trash(Some(actor), uid)? {
            return Ok(());
        }
        self.preventable_trash(actor, uid, true)
    }

    pub(crate) fn trash_corp_cost(&mut self, uid: Uid) -> Result<()> {
        self.trash_card(Some(Side::Corp), uid, true, TrashCause::Cost)
    }

    pub(crate) fn can_replace_heap(&self) -> bool {
        let p = &self.corp.identity;
        p.used != Some(self.serial)
            && definition(p.id)
                .is_some_and(|d| d.modifiers.contains(&cards::Modifier::RemoveBeforeHeap))
            && !self.suppressed(p.uid)
    }

    /// A single instruction may trash several cards (including attachments).
    /// Collect physical copies, then settle the destination before executing
    /// any reactions. A card already removed by another effect is ineligible.
    pub(crate) fn settle_heap(&mut self) -> Result<bool> {
        if self.runner_state.heap_targets.is_empty() {
            return Ok(false);
        }
        if self.can_replace_heap() {
            self.runner_state.heap_targets.retain(|&uid| {
                self.runner.discard.iter().any(|p| p.uid == uid)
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
        let start = self.runner.discard.len();
        for &uid in cards {
            if !self.runner.hand.iter().any(|p| p.uid == uid) {
                return Err("Card left grip before payment");
            }
            self.trash_card(Some(Side::Runner), uid, true, TrashCause::GripBatch)?;
        }
        runner::trashed(self, start)
    }

    pub(crate) fn trash_as_cost(&mut self, uid: Uid) -> Result<()> {
        self.trash_card(Some(Side::Runner), uid, true, TrashCause::Cost)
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
            return self.preventable_trash(side, uid, false);
        }
        self.trash_card(actor, uid, false, TrashCause::Direct)
    }

    fn preventable_trash(&mut self, actor: Side, uid: Uid, reveal: bool) -> Result<()> {
        if self.rig.iter().any(|p| p.uid == uid && p.faceup)
            && runner::protect::intercept(self, actor, uid)
        {
            return Ok(());
        }
        self.trash_card(Some(actor), uid, reveal, TrashCause::Direct)
    }

    pub(crate) fn trash_unpreventable(&mut self, actor: Side, uid: Uid) -> Result<()> {
        self.trash_card(Some(actor), uid, true, TrashCause::Direct)
    }

    // The first qualifying trash consumes this ordinal even if no card was
    // watching. A damage batch may contain several matching prints.
    pub(crate) fn faction_trash(&mut self, id: PrintId) -> Result<()> {
        let faction = &self.runner.identity.id.card().faction;
        if !faction.starts_with("neutral")
            && id.card().faction == *faction
            && self.runner_state.first_faction_trash.replace(self.serial) != Some(self.serial)
        {
            self.trigger_rezzed_roots(Event::FirstFactionTrash)?;
        }
        Ok(())
    }

    fn trash_card(
        &mut self,
        actor: Option<Side>,
        uid: Uid,
        reveal: bool,
        cause: TrashCause,
    ) -> Result<()> {
        if actor.is_some() && self.piece(uid).is_some_and(Piece::immune_to_trash) {
            return Ok(());
        }
        let objective = actor.and_then(|side| self.trash_target(side, uid));
        if actor == Some(Side::Corp)
            && let Some(id) = self.piece(uid).map(|p| p.id)
        {
            self.faction_trash(id)?;
        }
        if actor == Some(Side::Corp)
            && self.active == Side::Corp
            && self.corp.deck.iter().any(|p| p.uid == uid)
        {
            self.first_identity_trigger(Event::FirstOwnRdTrash, Some(uid))?;
        }
        if actor == Some(Side::Corp) && self.corp.hand.iter().any(|p| p.uid == uid) {
            self.trigger(self.corp.identity.uid, Event::CorpTrashedFromHq)?;
        }
        let mut first_corp = false;
        if self.rig.iter().any(|p| p.uid == uid && p.faceup) {
            self.trigger(uid, Event::TrashedFromRig)?;
        }
        if actor == Some(Side::Runner)
            && let Some(p) = self.piece(uid)
            && p.id.card().side == Side::Corp
        {
            if let Some(raid) = &mut self.heist {
                raid.collected(Some(uid));
            }
            self.corp_trash_observers(uid)?;
            if !self.trashed_corp_this_turn {
                first_corp = true;
                self.trashed_corp_this_turn = true;
            }
        }
        let grip_or_stack = self
            .runner
            .hand
            .iter()
            .chain(&self.runner.deck)
            .any(|p| p.uid == uid);
        let installed = self.installed().find(|p| p.uid == uid);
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
        // Replacing an installation and rule-driven cleanup have no acting
        // player. A source must still be active after the card leaves play.
        let local_trash = if corp_installed && actor.is_some() {
            self.servers
                .iter()
                .position(|site| site.root.iter().chain(&site.ice).any(|p| p.uid == uid))
        } else {
            None
        };
        let tracked = self.heist.as_ref().is_some_and(|raid| raid.tracked(uid));
        // Uninstalling can restore the other face of a double-sided card.
        let trash = if self.activity.is_some() {
            self.piece(uid).map(|p| Occurrence::Trash {
                from: self.location_before_move(uid),
                card: Source::from(p),
                by: actor.unwrap_or(p.id.card().side),
            })
        } else {
            None
        };
        let Some(mut p) = self.leave_play(uid)? else {
            return Ok(());
        };
        if let Some(fact) = trash {
            self.record_occurrence(fact);
        }
        // A facedown Corp card gets a new handle when it moves to
        // Archives, even if trashing during access reveals it immediately.
        if p.id.card().side == Side::Corp && !p.faceup && !p.rezzed {
            self.rotate(&mut p);
        }
        p.faceup = reveal || p.faceup || p.rezzed || p.id.card().side == Side::Runner;
        p.rezzed = false;
        let trashed_corp = actor == Some(Side::Runner) && p.id.card().side == Side::Corp;
        let hardware = actor == Some(Side::Runner) && p.id.card().kind == Kind::Hardware;
        let first_equipment = !grip_or_stack
            && matches!(p.id.card().kind, Kind::Hardware | Kind::Program)
            && self.runner_state.equipment_trashed.replace(self.serial) != Some(self.serial);
        let print = p.id;
        if let Some((index, host)) = retain {
            p.faceup = false;
            p.host = host;
            self.rig.insert(index.min(self.rig.len()), p);
        } else {
            self.discard_from(p, tracked);
        }
        if !grip_or_stack && print.card().side == Side::Runner && self.can_replace_heap() {
            self.runner_state.heap_targets.push(uid);
        }
        if print.card().side == Side::Runner {
            self.check_host_capacity(print)?;
        }
        if (corp_installed || own) && actor == Some(Side::Runner) && cause != TrashCause::HostLost {
            self.trigger_current(Side::Corp, Event::InstalledTrashedByRunner)?;
        }
        if corp_installed && trashed_corp {
            self.trigger(uid, Event::InstalledTrashedByRunner)?;
        }
        if rezzed {
            self.trigger(uid, Event::TrashedRezzed)?;
            if actor == Some(Side::Corp)
                && corp_installed
                && cause != TrashCause::HostLost
                && self.corp.identity.used != Some(self.serial)
                && self.matches_trigger(&self.corp.identity, Event::TrashedOwnRezzed)
            {
                self.trigger_on(self.corp.identity.uid, Event::TrashedOwnRezzed, Some(uid))?;
            }
        }
        if let Some(index) = local_trash {
            let event = Event::InstalledCorpTrashHere;
            let observers = self.servers[index]
                .root
                .iter()
                .filter(|p| p.rezzed && !self.suppressed(p.uid) && self.matches_trigger(p, event))
                .map(|p| p.uid)
                .collect::<Vec<_>>();
            for source in observers {
                self.trigger(source, event)?;
            }
        }
        runner::observe(
            self,
            &[
                first_corp.then_some(Event::FirstCorpCardTrashedByRunner),
                first_equipment.then_some(Event::FirstEquipmentTrashed),
                first_rig.then_some(Event::FirstRigTrash),
                first_own.then_some(Event::FirstTrashedOwn),
                program.then_some(Event::InstalledProgramTrashed),
                corp_installed.then_some(Event::InstalledCorpTrashed),
                trashed_corp.then_some(Event::RunnerTrashedCorp),
                hardware.then_some(Event::RunnerTrashedHardware),
                (cause == TrashCause::Cost && own).then_some(Event::PaidTrash),
            ],
        )?;
        if grip_or_stack
            && cause != TrashCause::GripBatch
            && self.runner.discard.last().is_some_and(|p| p.uid == uid)
        {
            runner::trashed(self, self.runner.discard.len() - 1)?;
        }
        if first_corp {
            crate::heist::systems::collected(self, false)?;
        }
        if let Some(side) = actor {
            self.trashed_objective(side, objective);
        }
        Ok(())
    }
}

// Public, one-encounter references occupy their own namespace. Keep both
// counters in journal entries so later playback can reproduce the same
// visible handle after the temporary object has gone away.
const TEMPORARY: u64 = 1 << 63;
pub(crate) fn encounter_handle(turn: u32, index: u16) -> u64 {
    TEMPORARY | (u64::from(turn) << 16) | u64::from(index)
}
