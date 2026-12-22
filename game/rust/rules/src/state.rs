use super::*;
use std::sync::Arc;
use trace7_cards::behavior::{Damage, DamageReport};
use trace7_entropy::{HANDLE, handles};

impl Piece {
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
            Piece {
                uid,
                id,
                handle: u64::from(uid),
                score_value: None,
                host: None,
                runner_seen: false,
                faceup: id.card().kind == Kind::Identity,
                rezzed: false,
                advancement: 0,
                advancement_spent: false,
                agenda: 0,
                credits: 0,
                power: 0,
                virus: 0,
                installed: 0,
                cannot_score: None,
                used: None,
            }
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
    /// The basic click and any additional clicks for an event or operation.
    pub fn play_clicks(id: PrintId) -> u8 {
        let c = id.card();
        if !matches!(c.kind, Kind::Event | Kind::Operation) {
            return 1;
        }
        if c.has_subtype("double") {
            2
        } else if c.has_subtype("triple") {
            3
        } else {
            1
        }
    }
    /// Printed play restrictions apply before payment on either side.
    pub(crate) fn can_play(&self, id: PrintId) -> bool {
        self.player(id.card().side).clicks >= Self::play_clicks(id)
            && definition(id).is_some_and(|d| self.unmet_requirement(d).is_none())
    }

    /// The order of printed restrictions determines which failure to display.
    pub fn unmet_requirement(&self, d: &cards::Definition) -> Option<cards::Condition> {
        use cards::Condition;
        d.requires.iter().copied().find(|c| !match *c {
            Condition::StoleThisTurn => self.stolen_this_turn,
            Condition::HardwareOrProgramInstalled => self
                .rig
                .iter()
                .any(|p| p.faceup && matches!(p.id.card().kind, Kind::Hardware | Kind::Program)),
            Condition::Threat(n) => self.runner.points.max(self.corp.points) >= n.into(),
            Condition::RunnerTagged => self.runner.tags > 0,
            Condition::MinimumTags(n) => self.runner.tags >= n,
            Condition::InterferenceLastTurn => self.interference_last_turn,
            Condition::SuccessfulLastTurn => self.successful_last_turn,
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
            repeats: corp
                .copies
                .iter()
                .any(|id| cards::effects(*id, Event::CorpAction).next().is_some())
                .then(Vec::new),
            installed_hq: false,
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
            ran: Vec::new(),
            breached: Vec::new(),
            successful: Vec::new(),
            successful_last_turn: false,
            stolen_this_turn: false,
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
    pub(crate) fn deal(&mut self, seat: Side) -> Result<()> {
        let hand = std::mem::take(&mut self.player_mut(seat).hand);
        self.next_handle += hand.len() as u64;
        self.player_mut(seat)
            .deck
            .splice(0..0, hand.into_iter().rev());
        self.shuffle(seat);
        self.draw(seat, 5)
    }
    pub fn draw(&mut self, seat: Side, count: usize) -> Result<()> {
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
            return self.ask(seat, seat, source, Effect::BottomBeforeDraw(n));
        }
        self.draw_into_hand(seat, count)
    }

    pub(crate) fn draw_into_hand(&mut self, seat: Side, count: usize) -> Result<()> {
        if seat.is_corp() && self.corp.deck.len() < count {
            self.win(Side::Runner, "exhaustion");
            return Ok(());
        }
        let n = count.min(self.player(seat).deck.len());
        let next = self.next_handle;
        self.next_handle += n as u64;
        let p = self.player_mut(seat);
        for (i, mut piece) in p.deck.drain(..n).enumerate() {
            piece.handle = next + i as u64;
            p.hand.push(piece);
        }
        Ok(())
    }
    pub fn pay(&mut self, side: Side, cost: i16) -> Result<()> {
        let p = self.player_mut(side);
        if cost < 0 || cost > p.credits {
            return Err("Insufficient credits");
        }
        p.credits -= cost;
        Ok(())
    }
    pub fn spend(&mut self, side: Side, clicks: u8) -> Result<()> {
        let p = self.player_mut(side);
        p.clicks = p.clicks.checked_sub(clicks).ok_or("Insufficient clicks")?;
        Ok(())
    }
    pub(crate) fn gain_clicks(&mut self, side: Side, count: u8) -> Result<()> {
        let player = self.player_mut(side);
        player.clicks = player.clicks.checked_add(count).ok_or("Click limit")?;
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
        self.winner = Some(side);
        self.reason = Some(reason.to_string());
        self.phase = Phase::Finished;
        self.funding = None;
        self.prompt = None;
        self.start_answer = None;
        self.queue.clear();
    }
    pub fn damage(&mut self, amount: usize, kind: Damage) -> Result<()> {
        self.deal_damage(amount, kind).map(drop)
    }

    pub(crate) fn deal_damage(&mut self, amount: usize, kind: Damage) -> Result<DamageReport> {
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
        if core && amount > 0 && self.runner_state.first_core != Some(self.serial) {
            self.runner_state.first_core = Some(self.serial);
            self.trigger(self.runner.identity.uid, Event::FirstCore)?;
        }
        runner::trashed(self, start)?;
        Ok(report)
    }
    pub(crate) fn take(&mut self, uid: Uid) -> Result<Piece> {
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
        zones
            .find_map(|zone| {
                zone.iter()
                    .position(|p| p.uid == uid)
                    .map(|i| zone.remove(i))
            })
            .ok_or("Missing physical copy")
    }
    /// Uninstalling and trashing both remove counters and recursively
    /// trash hosted cards, but only trashing sends the card to discard.
    pub(crate) fn detach(&mut self, uid: Uid) -> Result<Piece> {
        let mut p = self.take(uid)?;
        while let Some(child) = self.rig.iter().find(|p| p.host == Some(uid)).map(|p| p.uid) {
            self.trash(child)?;
        }
        p.runner_seen = false;
        p.host = None;
        p.credits = 0;
        p.clear_advancement();
        p.agenda = 0;
        p.power = 0;
        p.virus = 0;
        p.installed = 0;
        p.cannot_score = None;
        p.used = None;
        Ok(p)
    }
    pub(crate) fn trash_by(&mut self, actor: Side, uid: Uid) -> Result<()> {
        self.trash_card(Some(actor), uid, true)
    }

    pub fn trash(&mut self, uid: Uid) -> Result<()> {
        self.trash_card(None, uid, true)
    }

    /// Replacement and bulk trash do not expose an unrezzed Corp card.
    /// A trash during access instead carries its own disclosure.
    pub(crate) fn trash_installed(&mut self, actor: Option<Side>, uid: Uid) -> Result<()> {
        self.trash_card(actor, uid, false)
    }

    fn trash_card(&mut self, actor: Option<Side>, uid: Uid, reveal: bool) -> Result<()> {
        let objective = actor.and_then(|side| self.trash_target(side, uid));
        if actor == Some(Side::Runner)
            && let Some(p) = self.piece(uid)
            && p.id.card().side == Side::Corp
        {
            let rezzed = p.rezzed;
            if !self.stolen_this_turn && !self.trashed_corp_this_turn {
                self.trigger(self.corp.identity.uid, Event::FirstInterference)?;
            }
            self.trashed_corp_this_turn = true;
            if rezzed {
                self.trigger(uid, Event::TrashedRezzedByRunner)?;
            }
        }
        let grip_or_stack = self
            .runner
            .hand
            .iter()
            .chain(&self.runner.deck)
            .any(|p| p.uid == uid);
        let mut p = self.detach(uid)?;
        // A facedown Corp card gets a new handle when it moves to
        // Archives, even if trashing during access reveals it immediately.
        if p.id.card().side == Side::Corp && !p.faceup && !p.rezzed {
            self.rotate(&mut p);
        }
        p.faceup = reveal || p.faceup || p.rezzed || p.id.card().side == Side::Runner;
        p.rezzed = false;
        self.player_mut(p.id.card().side).discard.push(p);
        if grip_or_stack {
            runner::trashed(self, self.runner.discard.len() - 1)?;
        }
        if let Some(side) = actor {
            self.trashed_objective(side, objective);
        }
        Ok(())
    }
}
