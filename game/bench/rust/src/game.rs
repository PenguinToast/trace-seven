//! Native full-priority match state. This is a differential workbench.
//! Unsupported actions stop a trajectory instead of granting a pass or a win.
use crate::catalog::{Deck, Kind, Side, card};
use crate::deal::{CardId, Deal, Piles};
use crate::menu::hand_options;
use crate::reactions::{Finish, Handler};

#[cfg_attr(feature = "checkpoint", derive(serde::Serialize, serde::Deserialize))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    Mulligan,
    Start,
    Response,
    Action,
    Discard,
    End,
    Finished,
    Initiation,
    Movement,
    Jack,
    ApproachServer,
    SelectAccess,
    Access,
    Replace,
    Program,
    Effect,
    ApproachIce,
    Inward,
    Agenda,
    Funding,
    EncounterIce,
    EncounterChoice,
    Break,
    BreakerFunding,
    Toll,
    RigChoice,
    Trigger,
    CorpTrigger,
    Identity,
    Teia,
    RootChoice,
    AccessChoice,
    IceRez,
    Damage,
}

impl Phase {
    pub fn name(self) -> &'static str {
        match self {
            Self::Mulligan => "mulligan",
            Self::Start => "start-window",
            Self::Response => "response",
            Self::Action => "action",
            Self::Discard => "choice",
            Self::End => "end-window",
            Self::Finished => "finished",
            Self::Initiation => "initiation",
            Self::Movement | Self::Jack | Self::Inward => "movement",
            Self::ApproachIce => "approach-ice",
            Self::EncounterIce => "encounter-ice",
            Self::EncounterChoice
            | Self::Break
            | Self::BreakerFunding
            | Self::Toll
            | Self::RigChoice
            | Self::Trigger
            | Self::Identity
            | Self::Teia
            | Self::RootChoice
            | Self::Damage
            | Self::IceRez
            | Self::CorpTrigger => "choice",
            Self::ApproachServer => "approach-server",
            Self::SelectAccess
            | Self::AccessChoice
            | Self::Replace
            | Self::Program
            | Self::Effect
            | Self::Agenda
            | Self::Funding => "choice",
            Self::Access => "access",
        }
    }
    pub fn window(self) -> Option<&'static str> {
        if self == Self::Inward {
            return Some("inward");
        }
        matches!(
            self,
            Self::Start
                | Self::Response
                | Self::End
                | Self::Initiation
                | Self::Movement
                | Self::ApproachServer
                | Self::ApproachIce
                | Self::EncounterIce
        )
        .then(|| self.name())
    }
}

#[cfg_attr(feature = "checkpoint", derive(serde::Serialize, serde::Deserialize))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TriggerSubject {
    Server(
        #[cfg_attr(
            feature = "checkpoint",
            serde(deserialize_with = "crate::checkpoint::site")
        )]
        crate::servers::Site,
    ),
    Heap(usize),
}

#[cfg_attr(feature = "checkpoint", derive(serde::Serialize, serde::Deserialize))]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
#[cfg_attr(feature = "checkpoint", serde(default))]
pub struct Action {
    #[cfg_attr(
        feature = "checkpoint",
        serde(deserialize_with = "crate::checkpoint::name")
    )]
    pub kind: crate::StaticName,
    pub id: Option<CardId>,
    pub hand: Option<usize>,
    #[cfg_attr(
        feature = "checkpoint",
        serde(deserialize_with = "crate::checkpoint::optional_name")
    )]
    pub fixed_server: Option<crate::StaticName>,
    pub rig: Option<usize>,
    /// Public position under the rig host, for uninstalled cards on Madani.
    pub(crate) rig_hosted: Option<usize>,
    #[cfg_attr(
        feature = "checkpoint",
        serde(deserialize_with = "crate::checkpoint::optional_site")
    )]
    pub site: Option<crate::servers::Site>,
    pub ability_index: Option<u8>,
    #[cfg_attr(
        feature = "checkpoint",
        serde(deserialize_with = "crate::checkpoint::optional_name")
    )]
    pub ability_mode: Option<crate::StaticName>,
    #[cfg_attr(
        feature = "checkpoint",
        serde(deserialize_with = "crate::checkpoint::optional_name")
    )]
    pub access: Option<crate::StaticName>,
    // Access abilities belong to the accessed card's menu, not a rig action.
    pub access_rig: Option<usize>,
    pub(crate) access_event: bool,
    #[cfg_attr(
        feature = "checkpoint",
        serde(deserialize_with = "crate::checkpoint::optional_name")
    )]
    pub dynamic: Option<crate::StaticName>,
    #[cfg_attr(
        feature = "checkpoint",
        serde(deserialize_with = "crate::checkpoint::optional_name")
    )]
    pub mode: Option<crate::StaticName>,
    #[cfg_attr(
        feature = "checkpoint",
        serde(deserialize_with = "crate::checkpoint::optional_name")
    )]
    pub purpose: Option<crate::StaticName>,
    pub answer: Option<bool>,
    // Ordered text-only choices with no public mode or answer field.
    pub(crate) first_option: Option<bool>,
    pub(crate) named_type: Option<Kind>,
    pub(crate) named_print: bool,
    // Pelangi's public choices carry a label only in the TS oracle.
    pub(crate) ice_type: Option<u8>,
    pub contribution: Option<i16>,
    pub break_count: Option<u16>,
    pub sub_index: Option<u8>,
    pub boost_credits: Option<i16>,
    #[cfg_attr(
        feature = "checkpoint",
        serde(deserialize_with = "crate::checkpoint::optional_name")
    )]
    pub trigger: Option<crate::StaticName>,
    // The public target of a reaction, when two occurrences have the same source.
    pub trigger_subject: Option<TriggerSubject>,
    pub other: Option<usize>,
    pub(crate) corp_other: Option<usize>,
    // Private permutation reference. Never packed or used as an option feature.
    pub(crate) stack_slot: Option<usize>,
    // Explicitly projected position in a visible selection, if supplied.
    pub deck_position: Option<usize>,
    pub archives: Option<usize>,
    pub heap: Option<usize>,
    pub runner_score: Option<usize>,
    pub corp_score: Option<usize>,
    #[cfg_attr(
        feature = "checkpoint",
        serde(deserialize_with = "crate::checkpoint::optional_name")
    )]
    pub server: Option<crate::StaticName>,
    pub credit_cost: Option<i16>,
    pub click_cost: Option<u8>,
}

impl Action {
    // Naming an identity by title never points at the copy in play.
    pub(crate) fn identity_slot(&self, game: &Game) -> Option<usize> {
        if self.named_print {
            return None;
        }
        game.identities.iter().position(|&id| Some(id) == self.id)
    }
}

fn basic(kind: &'static str) -> Action {
    Action {
        kind,
        ..Action::default()
    }
}

#[cfg_attr(feature = "checkpoint", derive(serde::Serialize, serde::Deserialize))]
#[derive(Clone, Debug)]
pub struct Game {
    pub turn: u32,
    pub serial: u32,
    pub active: Side,
    pub side: Side,
    pub phase: Phase,
    pub winner: Option<Side>,
    #[cfg_attr(
        feature = "checkpoint",
        serde(default, deserialize_with = "crate::checkpoint::optional_name")
    )]
    pub reason: Option<crate::StaticName>,
    pub deal: Deal,
    pub credits: [i16; 2],
    pub clicks: [u8; 2],
    pub points: [i16; 2],
    pub(crate) scored_this_turn: u8,
    pub(crate) scored_older: bool,
    pub(crate) acted: bool,
    pub discard: [Vec<CardId>; 2],
    pub goals: [u8; 2],
    // Match.goal remains fixed even if Issuaq changes the Corp's objective.
    pub(crate) base_goal: u8,
    pub identities: [CardId; 2],
    #[cfg_attr(feature = "checkpoint", serde(skip))]
    pub(crate) nameable: Option<&'static [CardId]>,
    pub identity: crate::identity::Abilities,
    pub rig: crate::rig::Rig,
    pub servers: crate::servers::Servers,
    pub run: Option<crate::run::Run>,
    pub success: bool,
    pub tags: u8,
    pub core: u8,
    pub bad_pub: u8,
    pub passed: bool,
    pub scored: [Vec<CardId>; 2],
    pub resolving: Option<CardId>,
    pub(crate) recycled: Option<usize>,
    pub(crate) modes_left: usize,
    pub(crate) effect: crate::effects::Pending,
    pub(crate) delayed: crate::effects::Delayed,
    pub(crate) damage: Option<crate::encounter::Reaction>,
    pub revealed: Option<CardId>,
    pub(crate) samples: Option<Vec<usize>>,
    // Corp operations are public. Ordinary discards from HQ are facedown.
    pub(crate) archives_public: Vec<bool>,
    pub(crate) reactions: crate::reactions::Stack,
    #[cfg(feature = "listener-audit")]
    #[cfg_attr(feature = "checkpoint", serde(skip))]
    pub(crate) listener_tape: Option<Vec<String>>,
    selected: Vec<usize>,
}

impl Game {
    pub fn new(seed: &str, corp: &Deck, runner: &Deck) -> Result<Self, String> {
        crate::reactions::validate_sources()?;
        let deal = Deal::new(seed, &corp.copies, &runner.copies)?;
        Ok(Self {
            turn: 0,
            serial: 0,
            active: Side::Corp,
            side: Side::Corp,
            phase: Phase::Mulligan,
            winner: None,
            reason: None,
            deal,
            credits: [5; 2],
            clicks: [0; 2],
            points: [0; 2],
            scored_this_turn: 0,
            scored_older: false,
            acted: false,
            goals: [corp.goal.max(runner.goal); 2],
            base_goal: corp.goal.max(runner.goal),
            identities: [corp.identity, runner.identity],
            nameable: crate::catalog::nameable(&corp.format, &runner.format),
            identity: Default::default(),
            discard: Default::default(),
            archives_public: Vec::new(),
            reactions: Default::default(),
            #[cfg(feature = "listener-audit")]
            listener_tape: None,
            selected: Vec::new(),
            rig: Default::default(),
            servers: Default::default(),
            run: None,
            success: false,
            tags: 0,
            core: 0,
            bad_pub: 0,
            passed: false,
            scored: Default::default(),
            resolving: None,
            recycled: None,
            modes_left: 0,
            effect: Default::default(),
            delayed: Default::default(),
            damage: None,
            revealed: None,
            samples: None,
        })
    }

    pub fn piles(&self, owner: Side) -> &Piles {
        if owner.is_corp() {
            &self.deal.corp
        } else {
            &self.deal.runner
        }
    }
    pub fn hand(&self, owner: Side) -> &[CardId] {
        &self.piles(owner).hand
    }
    pub fn archive(&mut self, id: CardId, public: bool) {
        self.servers.added_archives = Some(self.serial);
        self.discard[0].push(id);
        self.archives_public.push(public);
    }

    pub fn visible_hand(&self, owner: Side) -> impl Iterator<Item = Option<CardId>> + '_ {
        self.hand_for(owner, self.side)
    }

    pub(crate) fn hand_for(
        &self,
        owner: Side,
        viewer: Side,
    ) -> impl Iterator<Item = Option<CardId>> + '_ {
        let breach = self.run.as_ref().filter(|_| owner.is_corp());
        self.hand(owner).iter().enumerate().map(move |(i, &id)| {
            (viewer == owner || breach.is_some_and(|r| r.seen_hq(i, id))).then_some(id)
        })
    }

    pub fn visible_discard(&self, owner: Side) -> impl Iterator<Item = Option<CardId>> + '_ {
        self.discard_for(owner, self.side)
    }

    pub(crate) fn discard_for(
        &self,
        owner: Side,
        viewer: Side,
    ) -> impl Iterator<Item = Option<CardId>> + '_ {
        self.discard[owner as usize]
            .iter()
            .enumerate()
            .map(move |(i, &id)| {
                (!owner.is_corp() || viewer == owner || self.archives_public[i]).then_some(id)
            })
    }

    pub fn actions(&self, out: &mut Vec<Action>) {
        out.clear();
        if crate::reactions::ordering(self) {
            return crate::reactions::options(self, out);
        }
        let player = self.side as usize;
        match self.phase {
            Phase::Mulligan => out.extend([basic("keep"), basic("mulligan")]),
            Phase::Start | Phase::Response | Phase::End => {
                crate::corp::options(self, out);
                crate::rig::priority(self, out);
                out.push(basic("continue"));
            }
            Phase::Discard => {
                for (i, &id) in self.hand(self.side).iter().enumerate() {
                    if !self.selected.contains(&i) {
                        out.push(Action {
                            id: Some(id),
                            hand: Some(i),
                            ..basic("select")
                        });
                    }
                }
            }
            Phase::Action if self.clicks[player] == 0 => out.push(basic("end-turn")),
            Phase::Action => {
                out.push(basic("credit"));
                if !self.piles(self.side).deck.is_empty() {
                    out.push(basic("draw"));
                }
                hand_options(self, out);
                if self.side.is_corp() {
                    crate::servers::options(self, out);
                    if self.tags > 0 && self.credits[0] >= 2 {
                        for (i, p) in self.rig.pieces.iter().enumerate() {
                            if card(p.id).kind == Kind::Resource
                                && self.deal.corp.hand.len()
                                    >= crate::rig::tags::trash_cost(self, i)
                            {
                                out.push(Action {
                                    id: Some(p.id),
                                    rig: Some(i),
                                    credit_cost: Some(2),
                                    ..basic("trash-resource")
                                });
                            }
                        }
                    }
                    if self.clicks[player] >= 3 {
                        out.push(Action {
                            click_cost: Some(3),
                            ..basic("purge")
                        });
                    }
                    crate::identity::abilities(self, out);
                    crate::corp::options(self, out);
                    crate::rig::corp_abilities(self, out);
                    crate::identity::mirror::restrict(self, out);
                } else {
                    for server in self.servers.iter() {
                        let price = crate::identity::run_cost(self, server.id);
                        let tax = crate::servers::roots::run_clicks(self, server.id);
                        if self.credits[1] < price
                            || self.clicks[1] <= tax
                            || !crate::servers::roots::can_run(self, server.id)
                        {
                            continue;
                        }
                        out.push(Action {
                            server: Some(server.id),
                            credit_cost: (price > 0).then_some(price),
                            click_cost: (tax > 0).then(|| tax + 1),
                            ..basic("run")
                        });
                    }
                    if self.tags > 0 && self.credits[1] >= 2 {
                        out.push(Action {
                            credit_cost: Some(2),
                            ..basic("remove-tag")
                        });
                    }
                    crate::identity::abilities(self, out);
                    crate::rig::options(self, out);
                }
            }
            Phase::Identity => crate::identity::choices(self, out),
            Phase::Teia => crate::servers::teia_options(self, out),
            Phase::RootChoice => crate::servers::roots::choices(self, out),
            Phase::Damage => crate::encounter::reactions::options(self, out),
            Phase::IceRez => crate::approach::rez_options(self, out),
            Phase::Finished => {}
            Phase::Replace => crate::servers::replacements(self, out),
            Phase::Program => crate::rig::replacements(self, out),
            Phase::Agenda => crate::corp::agenda_options(self, out),
            Phase::RigChoice => crate::rig::choices(self, out),
            // The shared stack has already handled ordering above.
            Phase::Trigger | Phase::CorpTrigger => {}
            Phase::EncounterIce | Phase::EncounterChoice => crate::encounter::options(self, out),
            Phase::Break | Phase::BreakerFunding => crate::breakers::options(self, out),
            Phase::Effect => crate::effects::options(self, out),
            _ => crate::run::options(self, out),
        }
    }

    fn start(&mut self, side: Side) {
        self.deal.runner_drawn = false;
        self.scored_this_turn = 0;
        self.servers.witches.clear();
        self.scored_older = false;
        self.acted = false;
        if side == Side::Runner {
            self.success = false
        }
        self.active = side;
        if side.is_corp()
            && let Some(id) = self.delayed.lockdown.take()
        {
            self.archive(id, true);
        }
        self.delayed.groove = None;
        self.delayed.esa = false;
        self.side = side;
        self.serial += 1;
        crate::rig::draw::refresh(self);
        self.turn += side.is_corp() as u32;
        self.clicks[side as usize] = if side.is_corp() {
            3u8.saturating_add_signed(std::mem::take(&mut self.delayed.next_clicks))
        } else {
            self.rig
                .base_clicks()
                .saturating_add_signed(std::mem::take(&mut self.delayed.next_clicks))
        };
        self.phase = Phase::Start;
    }

    fn turn_phase(&self) -> Phase {
        if self.active.is_corp() {
            Phase::CorpTrigger
        } else {
            Phase::Trigger
        }
    }

    pub(crate) fn turn_start_reactions(&mut self) -> Result<(), &'static str> {
        // Both seats passed priority. Refill once and snapshot both owners
        // before the first trigger can move a source or start another run.
        let mut w =
            crate::reactions::Window::new("turnStart", self.turn_phase(), Finish::TurnStart);
        if self.active == Side::Runner {
            crate::rig::credits::refill(self);
            crate::rig::runner_start(self, &mut w)?;
        }
        crate::servers::roots::turn::start(self, &mut w)?;
        w.start(self)
    }

    pub(crate) fn turn_end_reactions(&mut self) -> Result<(), &'static str> {
        let mut w = crate::reactions::Window::new("turnEnd", self.turn_phase(), Finish::TurnEnd);
        crate::servers::roots::turn::end(self, &mut w)?;
        crate::rig::turn_end(self, &mut w)?;
        w.start(self)
    }

    fn pass(&mut self) -> Result<(), &'static str> {
        if !self.passed {
            self.side = self.side.other();
            self.passed = true;
            return Ok(());
        }
        self.passed = false;
        self.side = self.active;
        match self.phase {
            Phase::Start => self.turn_start_reactions()?,
            Phase::Response => self.phase = Phase::Action,
            Phase::End => self.turn_end_reactions()?,
            _ => unreachable!(),
        }
        Ok(())
    }

    fn finish_actions(&mut self) -> Result<(), &'static str> {
        use crate::reactions::{Source, Window};
        let mut w = Window::new("actionEnd", Phase::Trigger, Finish::ActionEnd);
        crate::identity::action_end(self, &mut w);
        if self.active == Side::Runner {
            crate::rig::action_end(self, &mut w)?;
        } else {
            crate::servers::roots::action_end(self, &mut w)?;
            for &slot in &self.servers.witches {
                w.push(
                    Source::corp_score(self, slot)?,
                    "actionEnd",
                    Handler::WitchHunt,
                );
            }
        }
        w.start(self)
    }

    pub(crate) fn after_witch_removal(&mut self) -> Result<(), &'static str> {
        if crate::identity::take_tags(self, 3)? {
            self.identity.witch_tags = true;
            Ok(())
        } else {
            crate::reactions::resume(self)
        }
    }

    pub(crate) fn after_action_end(&mut self) {
        let size = self.hand_size(self.side);
        let discard = self.servers.skip_discard_turn != Some(self.serial);
        // A negative maximum is visible during the turn. It flatlines the
        // Runner only at the start of their discard phase, even with no grip.
        self.phase = if discard && self.side == Side::Runner && size < 0 {
            self.winner = Some(Side::Corp);
            self.reason = Some("flatline");
            Phase::Finished
        } else if discard && self.hand(self.side).len() > size.max(0) as usize {
            Phase::Discard
        } else {
            Phase::End
        };
    }

    pub(crate) fn finish_turn(&mut self) {
        crate::identity::turn_end(self);
        self.start(self.active.other());
    }

    fn choose_discard(&mut self, slot: usize) -> Result<(), &'static str> {
        let n = self.hand(self.side).len();
        if slot >= n || self.selected.contains(&slot) {
            return Err("Invalid discard slot");
        }
        self.selected.push(slot);
        if n - self.selected.len() > self.hand_limit(self.side) {
            return Ok(());
        }
        // Resolve all selections in order, then remove by original position.
        // Until the last prompt each index still addresses the original hand.
        let player = self.side as usize;
        let start = self.discard[player].len();
        let hand = if self.side.is_corp() {
            &mut self.deal.corp.hand
        } else {
            &mut self.deal.runner.hand
        };
        for &i in &self.selected {
            self.discard[player].push(hand[i]);
            if self.side.is_corp() {
                self.servers.added_archives = Some(self.serial);
                self.archives_public.push(false);
            }
        }
        self.selected.sort_unstable();
        for &i in self.selected.iter().rev() {
            hand.remove(i);
        }
        self.selected.clear();
        self.phase = Phase::End;
        if self.side == Side::Runner {
            crate::rig::offers::discarded(self, start);
        }
        Ok(())
    }

    pub fn hand_limit(&self, side: Side) -> usize {
        self.hand_size(side).max(0) as usize
    }

    pub(crate) fn hand_size(&self, side: Side) -> i16 {
        if side.is_corp() {
            crate::corp::hand_limit(self) as i16
        } else {
            self.rig.hand_limit(self.serial) as i16
                - i16::from(self.core)
                - crate::servers::roots::hand_penalty(self) as i16
        }
    }

    pub(crate) fn operation(&mut self, mut a: Action) -> Result<(), &'static str> {
        let player = self.side as usize;
        if a.dynamic == Some("discard-action") {
            let slot = a.archives.ok_or("Missing Archives slot")?;
            let id = *self.discard[0].get(slot).ok_or("Invalid Archives slot")?;
            if player != 0 || a.id != Some(id) || card(id).id != "petty_cash" {
                return Err("Unsupported Archives ability");
            }
            let cost = card(id).cost.ok_or("Missing Petty Cash price")?;
            if self.credits[0] < cost {
                return Err("Unaffordable Petty Cash");
            }
            // The Archives ability spends a click. The replay refunds it.
            self.discard[0].remove(slot);
            self.reactions
                .remove_archive(&mut self.archives_public, self.run.as_mut(), slot);
            if crate::corp::zwicky(self) {
                crate::effects::begin_income(self, id, cost, 5, true);
                return Ok(());
            }
            self.servers.removed.push(id);
            self.credits[0] += 5 - cost;
            crate::identity::operation(self);
            return Ok(());
        }
        if let Some(j) = a.rig_hosted {
            if self.side != Side::Runner
                || a.hand.is_some()
                || a.rig
                    .and_then(|i| self.rig.pieces.get(i))
                    .is_none_or(|p| card(p.id).id != "bling")
                || self.rig.bling.get(j).copied() != a.id
                || a.id.is_none()
            {
                return Err("Invalid Bling play");
            }
            // Reuse the ordinary payment path. This temporary slot is
            // consumed before any subsequent prompt or damage.
            a.rig_hosted = None;
            a.rig = None;
            a.hand = Some(self.deal.runner.hand.len());
            self.deal.runner.hand.push(self.rig.bling.remove(j));
        }
        let slot = a.hand.ok_or("Missing play slot")?;
        let id = *self.hand(self.side).get(slot).ok_or("Invalid play slot")?;
        if Some(id) != a.id {
            return Err("Mismatched play");
        }
        match card(id).kind {
            Kind::Asset | Kind::Upgrade | Kind::Ice | Kind::Agenda => {
                return crate::servers::install(self, a);
            }
            Kind::Resource | Kind::Hardware | Kind::Program => return crate::rig::install(self, a),
            _ => {}
        }
        let (gain, draw, lose) = match card(id).id.as_str() {
            "hedge_fund" => (9, 0, 0),
            "government_subsidy" => (15, 0, 0),
            "petty_cash" => (5, 0, 0),
            "your_digital_life" => ((self.deal.corp.hand.len() - 1) as i16, 0, 0),
            "nanomanagement" => (0, 0, 0),
            _ => return crate::effects::play(self, slot, id),
        };
        let cost = card(id).cost.ok_or("Missing printed price")?;
        if self.credits[player] < cost {
            return Err("Unaffordable play");
        }
        if self.side.is_corp() {
            self.deal.corp.hand.remove(slot);
            if gain > 0 && crate::corp::zwicky(self) {
                crate::effects::begin_income(self, id, cost, gain, false);
                return Ok(());
            }
            if self.servers.plutus == Some(id) {
                self.servers.removed.push(id);
            } else {
                self.archive(id, true);
            }
        } else {
            self.deal.runner.hand.remove(slot);
            self.discard[player].push(id);
        }
        self.credits[player] += gain - cost;
        self.clicks[player] = self.clicks[player].saturating_sub(1 + lose);
        if card(id).id == "nanomanagement" {
            self.clicks[player] += 2;
        }
        if draw != 0 {
            self.deal.draw(self.side.is_corp(), draw)?;
        }
        if self.side.is_corp() {
            crate::identity::operation(self);
        }
        Ok(())
    }

    /// Consume an action from the current ordered menu. Batch callers check
    /// indices before entry. Do not expose this state to the learning policy.
    pub fn apply(&mut self, a: Action) -> Result<(), &'static str> {
        self.identity.last_reveal = None;
        self.rig.inspected = [None; 2];
        self.resolve_action(a)?;
        if std::mem::take(&mut self.rig.aniccam_due) && self.winner.is_none() {
            if self.phase != Phase::Response || self.side != Side::Runner {
                return Err("Unsupported nested Aniccam draw");
            }
            crate::rig::draw(self, 1, false)?;
        }
        if let Some(reason) = self.run.as_ref().and_then(|r| r.interrupt) {
            return Err(reason);
        }
        crate::reactions::returned(self)?;
        crate::rig::resources::after_install(self)?;
        crate::rig::after_resource_action(self);
        crate::reactions::effect_returned(self)?;
        // A play reaction such as Nuvem can pause before the click loss.
        // Complete the action itself before offering actionEnd triggers.
        let terminal =
            self.delayed.terminal && self.phase == Phase::Response && self.winner.is_none();
        if terminal {
            self.clicks[0] = 0;
        }
        crate::identity::mirror::finish(self);
        // A terminal operation still offers Mirrormorph's optional income.
        // Resume actionEnd only after the Corp answers that prompt.
        if terminal && self.phase == Phase::Response {
            self.delayed.terminal = false;
            self.finish_actions()?;
        }
        Ok(())
    }

    fn resolve_action(&mut self, a: Action) -> Result<(), &'static str> {
        crate::rig::before_action(self, a)?;
        if crate::reactions::ordering(self) {
            return crate::reactions::choose(self, a);
        }
        let corp = self.side.is_corp();
        let seat = self.side as usize;
        if self.phase == Phase::Identity {
            return crate::identity::resolve(self, a);
        }
        if self.phase == Phase::Replace && self.servers.after_swap.is_some() {
            return crate::servers::teia_replace(self, a);
        }
        if self.phase == Phase::Replace
            && let Some(off) = self.identity.synapse
        {
            crate::servers::replace(self, a)?;
            return off.after_install(self);
        }
        if self.phase == Phase::Replace && crate::encounter::placing(self) {
            return crate::encounter::replace(self, a);
        }
        if self.phase == Phase::Replace && self.servers.barrier_source.is_some() {
            if crate::approach::barrier::install_parent(self).is_some() {
                return crate::servers::replace(self, a);
            }
            crate::servers::replace(self, a)?;
            crate::approach::barrier::resume(self)?;
            if self.phase == Phase::Agenda {
                return crate::corp::finish_agenda(self);
            }
            return Ok(());
        }
        if self.phase == Phase::Replace
            && let Some(offer) = self.identity.ob
        {
            crate::servers::replace(self, a)?;
            if !matches!(self.phase, Phase::Replace | Phase::RootChoice) {
                return crate::identity::ob::after_install(self, offer);
            }
            return Ok(());
        }
        if self.phase == Phase::IceRez {
            return crate::approach::rez_choice(self, a);
        }
        if self.phase == Phase::RootChoice {
            return crate::servers::roots::resolve(self, a);
        }
        if self.phase == Phase::Damage {
            return crate::encounter::reactions::apply(self, a);
        }
        if corp && a.kind == "ability" && a.corp_score.is_some() && self.phase.window().is_some() {
            return crate::servers::roots::scored_ability(self, a);
        }
        if corp
            && self.run.is_some()
            && self.phase.window().is_some()
            && a.kind == "ability"
            && a.id == Some(self.identities[0])
        {
            return crate::servers::roots::leo(self);
        }
        if corp
            && a.kind == "ability"
            && let Some((_, ice, _)) = a.site
            && self.phase.window().is_some()
        {
            if ice {
                return crate::approach::activate(self, a);
            }
            return crate::servers::roots::activate(self, a);
        }
        if self.phase == Phase::Teia {
            return crate::servers::teia_resolve(self, a);
        }
        if self.run.is_some() && a.kind == "ability" && a.id == Some(self.identities[1]) {
            return crate::rig::offers::activate_identity(self, a);
        }
        if !corp && a.kind == "ability" && a.other.is_some() && self.phase.window().is_some() {
            return crate::rig::spree::activate(self, a);
        }
        if self.run.is_some() && self.phase == Phase::Program {
            return crate::rig::replace(self, a);
        }
        if self.phase == Phase::RigChoice {
            return crate::rig::resolve(self, a);
        }
        if self.phase == Phase::Effect {
            return crate::effects::resolve(self, a);
        }
        if matches!(self.phase, Phase::EncounterIce | Phase::EncounterChoice) {
            return crate::encounter::apply(self, a);
        }
        if matches!(self.phase, Phase::Break | Phase::BreakerFunding) {
            return crate::breakers::apply(self, a);
        }
        if !corp
            && ((a.dynamic.is_some() && a.dynamic != Some("resource-action"))
                || (a.kind == "ability" && a.rig.is_some() && self.phase.window().is_some()))
        {
            crate::rig::pay(self, a)?;
            self.passed = false;
            return Ok(());
        }
        if self.phase == Phase::Agenda {
            return crate::corp::resolve_agenda(self, a);
        }
        if self.phase == Phase::Replace && self.run.as_ref().is_some_and(|r| r.vaporframe.is_some())
        {
            return crate::run::breach_cards::replace_vaporframe(self, a);
        }
        if self.phase == Phase::Replace && self.servers.agenda_id().is_some() {
            crate::servers::replace(self, a)?;
            return crate::corp::agendas::after_install(self);
        }
        if self.phase == Phase::Replace && self.servers.warm.is_some() {
            crate::servers::replace(self, a)?;
            return crate::servers::roots::turn::warm::complete(self);
        }
        if matches!(a.kind, "rez" | "score") && corp && !a.site.is_some_and(|s| s.1) {
            crate::corp::apply(self, a)?;
            self.passed = false;
            return Ok(());
        }
        if self.run.is_some() {
            return crate::run::apply(self, a);
        }
        match (self.phase, a.kind) {
            (Phase::Mulligan, "keep" | "mulligan") => {
                self.deal.mulligan(corp, a.kind == "mulligan")?;
                if corp {
                    self.side = Side::Runner;
                } else {
                    self.start(Side::Corp);
                }
            }
            (Phase::Start | Phase::Response | Phase::End, "continue") => self.pass()?,
            (Phase::Action, "end-turn") if self.clicks[seat] == 0 => {
                self.finish_actions()?;
            }
            (Phase::Action, kind) if self.clicks[seat] > 0 => {
                self.delayed.first_action = !self.acted;
                self.acted = true;
                crate::identity::mirror::begin(self, a);
                match kind {
                    "credit" => {
                        self.credits[seat] += 1;
                        self.clicks[seat] -= 1;
                    }
                    "purge" if corp && self.clicks[seat] >= 3 => {
                        self.clicks[seat] -= 3;
                        self.phase = Phase::Response;
                        crate::rig::purge(self)?;
                    }
                    "draw" if !self.piles(self.side).deck.is_empty() => {
                        let count = if corp {
                            1
                        } else {
                            crate::rig::basic_draw(self)
                        };
                        self.clicks[seat] -= 1;
                        if corp {
                            self.deal.draw(true, count)?;
                        } else {
                            crate::rig::draw(self, count, false)?;
                        }
                    }
                    "play" => self.operation(a)?,
                    "expend" if corp => crate::effects::expend::begin(self, a)?,
                    "run" if !corp => return crate::run::initiate(self, a),
                    "advance" if corp => crate::servers::advance(self, a)?,
                    "ability" if a.id == Some(self.identities[seat]) => {
                        crate::identity::activate(self)?
                    }
                    "ability"
                        if a.rig.is_some() && a.id.is_some_and(|id| card(id).id == "detente") =>
                    {
                        crate::rig::use_detente(self, a)?
                    }
                    "ability" if !corp => crate::rig::activate(self, a)?,
                    "ability"
                        if a.rig.is_some() && a.id.is_some_and(|id| card(id).id == "rotary") =>
                    {
                        crate::rig::trash_rotary(self, a)?
                    }
                    "ability" => crate::corp::apply(self, a)?,
                    "remove-tag" if !corp && self.tags > 0 && self.credits[1] >= 2 => {
                        self.tags -= 1;
                        self.credits[1] -= 2;
                        self.clicks[1] -= 1;
                        crate::rig::untag::resolve(
                            self,
                            crate::rig::untag::Resume::Window(Phase::Response),
                        )?;
                    }
                    "trash-resource" if corp && self.tags > 0 && self.credits[0] >= 2 => {
                        let i = a.rig.ok_or("Missing resource")?;
                        let p = self.rig.pieces.get(i).ok_or("Unknown resource")?;
                        if card(p.id).kind != Kind::Resource {
                            return Err("Invalid resource");
                        }
                        crate::rig::tags::pay_trash(self, i)?;
                    }
                    _ => return Err("Unimplemented action"),
                }
                if self.phase == Phase::Action {
                    self.phase = Phase::Response;
                }
            }
            (Phase::Replace, _) => return crate::servers::replace(self, a),
            (Phase::Program, _) => {
                crate::rig::replace(self, a)?;
                if self.resolving.is_some() && self.phase == Phase::Response {
                    crate::effects::finish(self);
                }
            }
            (Phase::Discard, "select") => {
                self.choose_discard(a.hand.ok_or("Missing discard slot")?)?
            }
            _ => return Err("Invalid action for phase"),
        }
        Ok(())
    }
}

pub(crate) fn on_action_end(g: &mut Game) -> Result<(), &'static str> {
    g.side = g.active;
    g.after_action_end();
    Ok(())
}

pub(crate) fn on_turn_end(g: &mut Game) -> Result<(), &'static str> {
    g.finish_turn();
    Ok(())
}

pub(crate) fn on_turn_start(g: &mut Game) -> Result<(), &'static str> {
    g.side = g.active;
    if g.active.is_corp() && g.deal.draw(true, 1).is_err() {
        g.winner = Some(Side::Runner);
        g.reason = Some("exhaustion");
        g.phase = Phase::Finished;
    } else {
        g.phase = Phase::Response;
    }
    Ok(())
}

pub(crate) fn on_witch_hunt(g: &mut Game, _: Action) -> Result<(), &'static str> {
    use crate::identity::synapse;
    if g.tags > 0 {
        g.tags = 0;
        if synapse::removed(g, synapse::Resume::WitchHunt)? {
            return Ok(());
        }
    }
    g.after_witch_removal()
}
