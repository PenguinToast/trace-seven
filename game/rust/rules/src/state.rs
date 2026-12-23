use super::*;
use std::sync::Arc;
use trace7_cards::behavior::{Damage, DamageReport};
use trace7_entropy::{HANDLE, handles};

impl Piece {
    pub(crate) fn immune_to_trash(&self) -> bool {
        self.rezzed
            && definition(self.id)
                .is_some_and(|d| d.modifiers.contains(&trace7_cards::Modifier::ImmuneToTrash))
    }

    pub(crate) fn issued(uid: Uid, id: PrintId) -> Self {
        Piece {
            uid,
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
            credit_spent: false,
            power_spent: false,
            agenda: 0,
            credits: 0,
            power: 0,
            virus: 0,
            installed: 0,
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
            self.credit_spent = self.credits == 0;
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
        if let Some(raid) = &mut self.heist {
            raid.moved(p.uid, (tracked || p.faceup).then(|| p.id.card().kind));
        }
        let side = p.id.card().side;
        self.added_archives |= side == Side::Corp;
        self.player_mut(side).discard.push(p);
    }

    /// The basic click and any additional clicks for an event or operation.
    pub fn play_clicks(&self, id: PrintId) -> u8 {
        let c = id.card();
        if !matches!(c.kind, Kind::Event | Kind::Operation) {
            return 1;
        }
        if c.has_subtype("double") {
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
        self.player(id.card().side).clicks >= self.play_clicks(id)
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
            Condition::BadPublicity => self.bad_pub > 0,
            Condition::StoleThisTurn => self.stolen_this_turn,
            Condition::ScoredThisTurn => self.scored_this_turn,
            Condition::CanForfeit => !self.corp.scored.is_empty(),
            Condition::ResourceInstalledLastTurn => self
                .runner_state
                .installed_resource
                .is_some_and(|turn| turn.checked_add(1) == Some(self.serial)),
            Condition::AccessedLastTurn => self
                .accessed_turn
                .is_some_and(|turn| turn.checked_add(1) == Some(self.serial)),
            Condition::StoleLastTurn(_) => self.stolen_last_turn,
            Condition::FirstAction => !self.acted,
            Condition::AllCentrals => self.all_centrals(),
            Condition::OtherCardInHq => self.corp.hand.len() >= 2,
            Condition::InstalledKind(kind) => self.pay_targets(kind).next().is_some(),
            Condition::HardwareOrProgramInstalled => {
                self.installed_hardware_or_programs().next().is_some()
            }
            Condition::Threat(n) => self.runner.points.max(self.corp.points) >= n.into(),
            Condition::RunnerTagged => self.runner.tags > 0,
            Condition::AnyCentral => self
                .successful
                .servers()
                .iter()
                .any(|s| crate::run::central(s)),
            Condition::MinimumTags(n, _) => self.runner.tags >= n,
            Condition::InterferenceLastTurn => self.interference_last_turn,
            Condition::SuccessfulLastTurn => self.successful_last_turn,
            Condition::CreditsBelow(n) => self.corp.credits < n,
            Condition::RanLastTurn(_) => self.ran_last_turn,
            Condition::UnsuccessfulLastTurn => self
                .failed_run
                .is_some_and(|serial| serial.checked_add(1) == Some(self.serial)),
            Condition::RunnerPoints(n) => self.runner.points >= n.into(),
        })
    }

    pub fn new(seed: &str, decks: [Deck; 2]) -> Result<Self> {
        Self::with_setup(seed, decks, None)
    }
    pub fn with_setup(
        seed: &str,
        [corp, runner]: [Deck; 2],
        scenario: Option<(mission::Mission, setup::Setup)>,
    ) -> Result<Self> {
        let mut g = Self::inventory(seed, [corp, runner], 5)?;
        if let Some((mission, setup)) = scenario {
            g.mission = Some(mission);
            setup.deal(&mut g)?;
        } else {
            for side in [Side::Corp, Side::Runner] {
                g.deal(side)?;
            }
        }
        Ok(g)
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
            different_action: false,
            secret_server: None,
            repeats: corp
                .copies
                .iter()
                .chain(std::iter::once(&corp.identity))
                .any(|id| cards::effects(*id, Event::CorpAction).next().is_some())
                .then(Vec::new),
            installed_hq: false,
            installed_roots: Vec::new(),
            removed_tag: false,
            agenda_op_credit: false,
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
            manual_windows: [false; 2],
            run_timing: None,
            manual_funding: [false; 2],
            funding: None,
            prevention: None,
            run: None,
            winner: None,
            reason: None,
            bad_pub: 0,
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
            purged: false,
            trashed_corp_this_turn: false,
            interference_last_turn: false,
            random_index: 0,
            generation: 0,
            chance: Some(Chance::new(seed)),
            handles: Arc::new(Handles(seed.as_bytes().to_vec())),
            next_handle: u64::from(next),
            prompt: None,
            queue: Vec::new(),
            turn_order: None,
            runner_turn_order: None,
            passed: false,
            turn_passes: Default::default(),
            start_interrupted: false,
            start_smart: None,
            start_answer: None,
            combined: false,
            selected: Vec::new(),
            revealed: Vec::new(),
            archives_revealed: Vec::new(),
            corp_look: Vec::new(),
            runner_look: Vec::new(),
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
    pub fn installed(&self) -> impl Iterator<Item = &Piece> {
        self.rig.iter().chain(
            self.servers
                .iter()
                .flat_map(|s| s.root.iter().chain(&s.ice)),
        )
    }
    pub fn piece(&self, uid: Uid) -> Option<&Piece> {
        self.installed()
            .chain(self.corp.pieces())
            .chain(self.runner.pieces())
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
            .chain(self.corp.pieces_mut())
            .chain(self.runner.pieces_mut())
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
    pub fn handle(&self, card: &Piece) -> String {
        self.public_handle(card.handle)
    }
    pub(crate) fn public_handle(&self, handle: u64) -> String {
        let mut out = [0; HANDLE];
        handles(&self.handles.0, handle, &mut out);
        String::from_utf8(out.to_vec()).expect("base64 handle")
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
    pub(crate) fn shuffle_hand_back(&mut self, seat: Side) {
        self.return_and_shuffle(seat, 0);
    }
    fn return_and_shuffle(&mut self, seat: Side, fixed: usize) {
        let hand = self.player_mut(seat).hand.split_off(fixed);
        self.next_handle += hand.len() as u64;
        self.player_mut(seat)
            .deck
            .splice(0..0, hand.into_iter().rev());
        self.shuffle(seat);
    }
    pub(crate) fn deal(&mut self, seat: Side) -> Result<()> {
        let fixed = self.kept_opening(seat);
        self.return_and_shuffle(seat, fixed);
        let opening = self.opening_size(seat);
        self.draw(seat, opening - fixed)
    }

    pub(crate) fn trash_hand(&mut self, seat: Side) -> Result<()> {
        let mut hand = std::mem::take(&mut self.player_mut(seat).hand);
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
            self.runner.discard.append(&mut hand);
            runner::trashed(self, start)
        }
    }
    pub fn draw(&mut self, seat: Side, count: usize) -> Result<()> {
        self.prepare_draw(seat, count, false)
    }
    pub(crate) fn draw_together(&mut self, count: usize) -> Result<()> {
        self.prepare_draw(Side::Runner, count, true)
    }
    fn prepare_draw(&mut self, seat: Side, count: usize, shared: bool) -> Result<()> {
        if seat == Side::Runner && self.runner_state.draw_blocked {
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
    /// Check exhaustion after any before-draw effects, before either
    /// player moves a card. Handles are issued in active-player order.
    pub(crate) fn shared_draw_into_hand(&mut self, count: usize) -> Result<()> {
        if self.corp.deck.len() < count {
            self.win(Side::Runner, "exhaustion");
            return Ok(());
        }
        self.draw_into_hand(self.active, count)?;
        self.draw_into_hand(self.active.other(), count)
    }

    pub(crate) fn draw_into_hand(&mut self, seat: Side, count: usize) -> Result<()> {
        if seat.is_corp() && self.corp.deck.len() < count {
            self.win(Side::Runner, "exhaustion");
            return Ok(());
        }
        let n = count.min(self.player(seat).deck.len());
        if let Some(activity) = &mut self.activity {
            activity.drawn[seat as usize] += n as u64;
        }
        let next = self.next_handle;
        self.next_handle += n as u64;
        let p = self.player_mut(seat);
        for (i, mut piece) in p.deck.drain(..n).enumerate() {
            piece.handle = next + i as u64;
            p.hand.push(piece);
        }
        Ok(())
    }
    /// A card effect may also specify a negative gain.
    /// Printed card payouts are distinct from a click, a system grant, or
    /// moving a credit between pools. Each payout is one occurrence.
    pub(crate) fn card_gain(&mut self, source: Uid, side: Side, amount: i16) -> Result<()> {
        self.gain(side, amount)?;
        if side == Side::Corp
            && amount > 0
            && !self.agenda_op_credit
            && self
                .piece(source)
                .is_some_and(|p| matches!(p.id.card().kind, Kind::Agenda | Kind::Operation))
        {
            self.agenda_op_credit = true;
            self.trigger(self.corp.identity.uid, Event::FirstAgendaOpCredit)?;
        }
        Ok(())
    }

    pub(crate) fn gain(&mut self, side: Side, amount: i16) -> Result<()> {
        if amount < 0 {
            self.lose_credits(side, amount.saturating_neg());
            return Ok(());
        }
        let credits = &mut self.player_mut(side).credits;
        *credits = credits.checked_add(amount).ok_or("Credit limit")?;
        self.record_gain(side, amount);
        Ok(())
    }

    /// Loss, unlike payment, is limited to the credits on hand.
    pub(crate) fn lose_credits(&mut self, side: Side, amount: i16) -> i16 {
        let credits = &mut self.player_mut(side).credits;
        let lost = amount.clamp(0, *credits);
        *credits -= lost;
        self.record_gain(side, -lost);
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
        Ok(())
    }
    pub fn spend(&mut self, side: Side, clicks: u8) -> Result<()> {
        let p = self.player_mut(side);
        p.clicks = p.clicks.checked_sub(clicks).ok_or("Insufficient clicks")?;
        // Paying a click before the action phase also precludes Priority
        // cards. A lost click is not a payment and does not enter here.
        if self.active == side && clicks > 0 {
            self.acted = true;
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
            && self
                .run
                .as_ref()
                .is_some_and(|r| !r.single_access && r.phase != crate::run::Window::RunEnd)
        {
            self.runner_state.run_clicks =
                Some((self.serial, self.run_click_gains().saturating_add(1)));
        }
        Ok(())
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
        let core = kind == Damage::Core;
        let mut report = DamageReport::default();
        // Lethal damage ends the game before sampling any cards, revealing
        // the grip to the opponent or changing the Runner's hand limit.
        if amount > self.runner.hand.len() {
            self.win(Side::Corp, "flatline");
            return Ok(report);
        }
        if core {
            self.runner.core = self
                .runner
                .core
                .saturating_add(u8::try_from(amount).unwrap_or(u8::MAX));
        }
        let start = self.runner.discard.len();
        for _ in 0..amount {
            let i = self.random(self.runner.hand.len());
            let mut p = self.runner.hand.remove(i);
            report.trashed.push(p.id);
            p.faceup = true;
            self.runner.discard.push(p);
        }
        if amount > 0 {
            runner::trash_reactions(self, start, Some(kind))?;
        }
        Ok(report)
    }
    pub(crate) fn take(&mut self, uid: Uid) -> Result<Piece> {
        if let Some(run) = &mut self.run {
            run.trash_on_end.retain(|&id| id != uid);
        }
        let Self {
            corp,
            runner,
            rig,
            servers,
            ..
        } = self;
        let mut zones = [
            rig,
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
        let p = zones
            .find_map(|zone| {
                zone.iter()
                    .position(|p| p.uid == uid)
                    .map(|i| zone.remove(i))
            })
            .ok_or("Missing physical copy")?;
        if let Some(raid) = &mut self.heist {
            raid.moved(uid, None);
        }
        Ok(p)
    }
    pub(crate) fn trash_hosted(&mut self, uid: Uid) -> Result<()> {
        while let Some(child) = self.rig.iter().find(|p| p.host == Some(uid)).map(|p| p.uid) {
            self.trash(child)?;
        }
        Ok(())
    }

    /// Uninstalling and trashing both remove counters and recursively
    /// trash hosted cards, but only trashing sends the card to discard.
    pub(crate) fn detach(&mut self, uid: Uid) -> Result<Piece> {
        let mut p = self.take(uid)?;
        self.trash_hosted(uid)?;
        p.runner_seen = false;
        // A vanished target leaves a consumed choice. Reinstalling the same
        // piece does not restore the link to its prior instance.
        self.runner_state
            .designated
            .retain(|(source, _)| *source != uid);
        self.runner_state.marked_ice.retain_mut(|(source, target)| {
            if *target == Some(uid) {
                *target = None;
            }
            *source != uid
        });
        p.host = None;
        p.credits = 0;
        p.credit_spent = false;
        p.power_spent = false;
        p.clear_advancement();
        p.scored_advancement = 0;
        p.scored_turn = None;
        p.agenda = 0;
        p.power = 0;
        p.virus = 0;
        p.installed = 0;
        p.cannot_score = None;
        p.used = None;
        p.first_advanced = None;
        Ok(p)
    }

    /// A faceup card can replace its destination when it leaves the rig.
    /// Trash from grip/stack never qualifies, even for the same design.
    pub(crate) fn leave_play(&mut self, uid: Uid) -> Result<Option<Piece>> {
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
    pub(crate) fn trash_from_hq(&mut self, uid: Uid) -> Result<()> {
        self.trash_card(Some(Side::Corp), uid, false, false)
    }

    pub(crate) fn trash_accessed(&mut self, uid: Uid) -> Result<()> {
        self.trash_card(Some(Side::Runner), uid, true, false)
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
        self.trash_card(Some(actor), uid, true, false)
    }

    pub(crate) fn trash_as_cost(&mut self, uid: Uid) -> Result<()> {
        self.trash_card(Some(Side::Runner), uid, true, true)
    }

    pub fn trash(&mut self, uid: Uid) -> Result<()> {
        self.trash_card(None, uid, true, false)
    }

    /// Replacement and bulk trash do not expose an unrezzed Corp card.
    /// A trash during access instead carries its own disclosure.
    pub(crate) fn trash_installed(&mut self, actor: Option<Side>, uid: Uid) -> Result<()> {
        if !self.payable_trash(actor, uid)? {
            return Ok(());
        }
        self.trash_card(actor, uid, false, false)
    }

    fn trash_card(
        &mut self,
        actor: Option<Side>,
        uid: Uid,
        reveal: bool,
        paid: bool,
    ) -> Result<()> {
        if actor.is_some() && self.piece(uid).is_some_and(Piece::immune_to_trash) {
            return Ok(());
        }
        let objective = actor.and_then(|side| self.trash_target(side, uid));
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
        let program = installed.is_some_and(|p| p.faceup && p.id.card().kind == Kind::Program);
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
        let Some(mut p) = self.leave_play(uid)? else {
            return Ok(());
        };
        // A facedown Corp card gets a new handle when it moves to
        // Archives, even if trashing during access reveals it immediately.
        if p.id.card().side == Side::Corp && !p.faceup && !p.rezzed {
            self.rotate(&mut p);
        }
        p.faceup = reveal || p.faceup || p.rezzed || p.id.card().side == Side::Runner;
        p.rezzed = false;
        let trashed_corp = actor == Some(Side::Runner) && p.id.card().side == Side::Corp;
        let hardware = actor == Some(Side::Runner) && p.id.card().kind == Kind::Hardware;
        self.discard_from(p, tracked);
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
                first_rig.then_some(Event::FirstRigTrash),
                first_own.then_some(Event::FirstTrashedOwn),
                program.then_some(Event::InstalledProgramTrashed),
                corp_installed.then_some(Event::InstalledCorpTrashed),
                trashed_corp.then_some(Event::RunnerTrashedCorp),
                hardware.then_some(Event::RunnerTrashedHardware),
                (paid && own).then_some(Event::PaidTrash),
            ],
        )?;
        if grip_or_stack {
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
