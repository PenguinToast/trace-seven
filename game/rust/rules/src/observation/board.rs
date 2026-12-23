//! Materialize public state and the acting seat's own cards. Project only
//! the values used for decisions and forget the engine handles at this boundary.
use super::*;
use crate::{
    Effect, Kind, Phase, Piece, definition, run, runner,
    visibility::{Board, Zone, replacement},
};
use Side::{Corp, Runner};

impl Board<'_> {
    fn counters(&self, p: &Piece) -> Counters {
        Counters {
            agenda: p.agenda.into(),
            credit: p.credits.into(),
            power: p.power.into(),
            virus: p.virus.into(),
            advancement: p.advancement.into(),
        }
    }
    pub(crate) fn observed(&self, p: &Piece, zone: Zone) -> Card {
        let g = self.g;
        let installed = zone == Zone::Installed;
        let mut card = Card {
            uid: g.handle(p),
            counters: self.counters(p),
            ..Card::default()
        };
        if installed {
            card.hosted.extend(
                self.installed_children(p)
                    .map(|q| self.observed(q, Zone::Installed)),
            );
        }
        if !self.visible(p, zone) {
            if installed && self.seat == Runner && p.id.card().side == Corp && p.runner_seen {
                card.seen_id = Some(p.id);
            }
            return card;
        }
        card.id = Some(p.id);
        card.rezzed = p.rezzed;
        card.cannot_score = g.cannot_score(p.uid);
        if installed || matches!(zone, Zone::Scored | Zone::CorpScored | Zone::Identity) {
            card.used = turn_limits(g, p, self.seat)
                .unwrap_or_default()
                .into_iter()
                .map(|(_, used)| used)
                .collect();
        }
        if installed && p.id.card().kind == Kind::Ice && self.seat == Corp {
            card.rez_cost = g.ice_rez_cost(p).map(i64::from);
        }
        if p.id.card().kind == Kind::Agenda {
            card.advancement = Some(g.requirement(p).into());
        }
        if !installed {
            return card;
        }
        card.installed_this_turn =
            p.id.card().side == self.seat && g.serial != 0 && p.installed == g.serial;
        card.suppressed = g.suppressed(p.uid)
            && !g.silenced_by_host(p.uid)
            && g.run
                .as_ref()
                .and_then(|r| r.source)
                .and_then(|uid| g.piece(uid))
                .is_some();
        if p.id.card().strength.is_some() {
            card.strength = run::with_sources(g, p, |_, _| {})
                .or(p.id.card().strength)
                .map(i64::from);
        }
        if definition(p.id).and_then(|d| d.ice).is_none() {
            return card;
        }
        let live = g
            .run
            .as_ref()
            .map(|r| r.displayed())
            .filter(|r| r.ice == Some(p.uid));
        if live.is_some() || p.rezzed && g.runner_state.primary_types.contains(&p.uid) {
            card.ice_types = Some(
                ["barrier", "code gate", "sentry"]
                    .into_iter()
                    .filter(|t| g.ice_has_type(p, t))
                    .collect(),
            );
        }
        card.subs = run::live_subroutines(g, p)
            .enumerate()
            .map(|(i, sub)| {
                let status = live.and_then(|r| r.subs.get(i));
                let mut effect = if let Some(rule) = replacement(g, p, i) {
                    Consequence {
                        damage: Some(rule.net.into()),
                        ..Default::default()
                    }
                } else {
                    row::consequence(p.id, sub).unwrap_or_default()
                };
                if g.run
                    .as_ref()
                    .is_some_and(|r| r.ice == Some(p.uid) && r.subroutine_end_prevented())
                    && effect.end.take().is_some()
                    && matches!(sub.instruction, trace7_cards::Subroutine::EndRun)
                {
                    effect.safe_to_fire = true;
                }
                Row {
                    broken: status.is_some_and(|s| s.broken),
                    fired: status.is_some_and(|s| s.fired),
                    effect,
                }
            })
            .collect();
        card
    }

    fn player_stats(&self, owner: Side) -> Player {
        let g = self.g;
        let p = g.player(owner);
        let zone = if owner == Corp {
            Zone::CorpScored
        } else {
            Zone::Scored
        };
        let visible = self.hand_visible(owner);
        let mut stats = Player {
            identity: Some(p.identity.id),
            identity_counters: self.counters(&p.identity),
            face: p.identity.face,
            limit: g.hand_limit(owner) as i64,
            scored: p.scored.iter().map(|q| self.observed(q, zone)).collect(),
            other: p
                .removed
                .iter()
                .chain(&p.resolving)
                .chain(self.revealed_search(owner))
                .map(|q| self.observed(q, self.other_zone(q)))
                .collect(),
            visible_hand: p
                .hand
                .iter()
                .filter(|q| self.seat != owner && visible(q))
                .map(|q| self.observed(q, Zone::Revealed))
                .collect(),
            discard: self
                .discard(owner)
                .map(|q| self.observed(q, Zone::Discard))
                .collect(),
            active_identity: (!g.suppressed(p.identity.uid)).then_some(p.identity.id),
            credits: p.credits.into(),
            clicks: p.clicks.into(),
            points: p.points.into(),
            goal: g.goal_for(owner).into(),
            deck: p.deck.len() as i64,
            hand_size: p.hand.len(),
            ..Player::default()
        };
        match owner {
            Corp => {
                stats.bad_pub = g.bad_pub.into();
                stats.scored_this_turn = g.scored_points.into();
            }
            Runner => {
                stats.tags = p.tags.into();
                stats.link = runner::link(g).into();
                stats.stolen_last_turn = g.last_stolen_points.into();
                stats.stolen_from.clone_from(&g.observed.stolen_from);
                stats.memory = runner::memory(g).into();
                stats.max_memory = runner::max_memory(g).into();
            }
        }
        stats
    }

    fn run_state(&self) -> Option<Run> {
        let g = self.g;
        let live = g.run.as_ref()?;
        if live.off_run() && live.single_access {
            return None;
        }
        let r = live.displayed();
        let passed =
            matches!(r.phase, run::Window::Movement | run::Window::JackOut) && r.ice.is_some();
        let ahead = r
            .position
            .saturating_sub(usize::from(passed))
            .min(g.server(&r.server).map_or(0, |s| s.ice.len()));
        let source = r.source.and_then(|uid| g.piece(uid)).filter(|p| {
            p.id.card().side == self.seat
                || p.rezzed
                || p.faceup
                || g.player(p.id.card().side)
                    .resolving
                    .iter()
                    .any(|q| q.uid == p.uid && self.other_zone(q) != Zone::Hand)
        });
        Some(Run {
            source_handle: source.map(|p| g.handle(p)),
            phase: r.phase.name(),
            source: source.map(|p| p.id),
            server: r.server.clone(),
            position: r.position,
            temporary: r.temporary_ice().is_some(),
            ice_ahead: if r.off_run() { 0 } else { ahead },
            ice: r
                .ice
                .and_then(|uid| g.piece(uid))
                .map(|p| self.observed(p, Zone::Installed)),
            no_access: r.breaks.no_access || r.access_limit == Some(0),
            no_steal: r.locked && !r.single_access,
            credits: r
                .credits
                .saturating_add(r.funded_event(g).map_or(0, |p| p.credits))
                .into(),
        })
    }

    pub(super) fn decision_focus(&self, p: &Piece) -> Card {
        self.observed(p, Zone::Hand)
    }

    /// An access can name a copy already on the seat's board. Reuse its
    /// public handle so the policy counts the focus and that slot once.
    /// An access alone never grants a persistent deck or set-aside handle.
    fn access_focus(&self, p: &Piece) -> Card {
        let g = self.g;
        let linked = g.installed().any(|q| q.uid == p.uid)
            || self
                .discard(Corp)
                .any(|q| q.uid == p.uid && self.visible(q, Zone::Discard))
            || (self.hand_visible(Corp)(p) && g.corp.hand.iter().any(|q| q.uid == p.uid));
        Card {
            uid: if linked { g.handle(p) } else { "access".into() },
            id: Some(p.id),
            ..Default::default()
        }
    }
}

impl Game {
    /// The trusted match wrapper passes the menu already authorized for this
    /// revision. Returning an error for observers prevents crossed-seat reads.
    pub fn observe(&self, seat: Side, menu: &[Action]) -> Result<Observation, String> {
        if self.side != seat || self.winner.is_some() {
            return Err("No acting decision for this seat".into());
        }
        let b = Board { g: self, seat };
        let mut trace = None;
        let mut psi = None;
        let mut focus = None;
        if self.funding.is_none()
            && self.prevention.is_none()
            && self.phase == Phase::Choice
            && let Some(prompt) = self.prompt
        {
            match prompt.effect {
                Effect::Psi(_) => {
                    let source = self.piece(prompt.source).ok_or("Missing psi source")?;
                    let hidden = self
                        .corp
                        .deck
                        .iter()
                        .chain(&self.corp.hand)
                        .any(|p| p.uid == prompt.source);
                    psi = Some(Psi {
                        id: source.id,
                        uid: if hidden {
                            "access".into()
                        } else {
                            self.handle(source)
                        },
                        copied_from: self
                            .instruction_print(source.uid)
                            .map(trace7_cards::rule_print)
                            .filter(|id| *id != source.id),
                        pool_locked: self.locked_pool_event().is_some(),
                        available: [Corp, Runner]
                            .map(|owner| crate::psi::available(self, owner).into()),
                        limit: crate::psi::limit(self).into(),
                    })
                }
                Effect::Trace(bid) => {
                    trace = Some(Trace {
                        base: bid.base.into(),
                        link: crate::trace::link(self, bid).into(),
                        corp: bid.corp.map(i64::from),
                        runner: bid.runner.map(i64::from),
                    })
                }
                _ => {
                    focus = self
                        .piece(prompt.source)
                        .filter(|p| p.faceup || p.rezzed || p.id.card().side == seat)
                        .map(|p| b.decision_focus(p));
                }
            }
        }
        if self.phase == Phase::Runner {
            use runner::Pending;
            let source = match self.runner_pending.as_ref() {
                // The searching seat can identify the event it played.
                // The stack order never enters this focus.
                Some(Pending::Search { source } | Pending::Searched { source, .. })
                    if seat == Runner =>
                {
                    Some(*source)
                }
                Some(
                    Pending::MarkIce { source }
                    | Pending::CombinedPump { source, .. }
                    | Pending::BuyPower { source, .. }
                    | Pending::RunTarget { source }
                    | Pending::ChooseBreachServer { source, .. }
                    | Pending::CentralAccess { source, .. }
                    | Pending::StackInstall { source, .. }
                    | Pending::HeapProgram { source }
                    | Pending::TradeProgram { source, .. }
                    | Pending::Virus { source, .. }
                    | Pending::AccessCredits { source, .. }
                    | Pending::Mark { source }
                    | Pending::OptionalRun { source, .. }
                    | Pending::CounterRewards { source, .. }
                    | Pending::TrashReward { source, .. }
                    | Pending::Route { source, .. }
                    | Pending::DerezPower { source, .. }
                    | Pending::AccessPower { source, .. }
                    | Pending::AccessVirus { source, .. }
                    | Pending::Reward { source },
                ) => Some(*source),
                Some(Pending::Resource(q)) => Some(q.source),
                _ => None,
            };
            focus = source
                .and_then(|uid| self.piece(uid))
                .filter(|p| p.faceup || p.rezzed || p.id.card().side == seat)
                .map(|p| b.decision_focus(p));
        }
        if let Some(runner::Pending::Host { incoming }) = &self.runner_pending
            && self.phase == Phase::Runner
            && seat == Runner
        {
            focus = Some(b.decision_focus(incoming));
        }
        if self.phase == Phase::Run
            && let Some(r) = self
                .run
                .as_ref()
                .filter(|r| r.phase == run::Window::ApproachCost)
        {
            focus = r
                .focus
                .and_then(|uid| self.piece(uid))
                .filter(|p| b.visible(p, Zone::Installed))
                .map(|p| b.decision_focus(p));
        }
        let accessed = run::viewed_access(self, seat);
        let access = accessed.map(|p| self.access_position(p.uid));
        let accessing = accessed.map(|p| Card {
            id: Some(p.id),
            uid: "access".into(),
            ..Default::default()
        });
        if self.phase == Phase::Run
            && self
                .run
                .as_ref()
                .is_some_and(|r| r.phase == run::Window::Access)
        {
            focus = accessed.map(|p| b.access_focus(p));
        }
        let central_runs = if seat == Runner && self.active == Runner && self.heist.is_none() {
            ["hq", "rd", "archives"]
                .into_iter()
                .filter(|k| self.successful.servers().iter().any(|s| s == *k))
                .map(String::from)
                .collect()
        } else {
            vec![]
        };
        let (run_events, run_event_count, psi_result) = self.observed_events();
        let reveals = self
            .observed
            .grip
            .iter()
            .filter(|_| seat == Corp)
            .map(|id| Card {
                id: Some(*id),
                ..Default::default()
            })
            .collect();
        Ok(Observation {
            reveals,
            run_events,
            run_event_count,
            psi_result,
            corp_shuffles: self.observed.corp_shuffles,
            corp_draws: self.observed.corp_draws,
            hq_changes: if seat == Runner {
                self.observed.hq.clone()
            } else {
                Default::default()
            },
            access_server: access.map(|(server, _, _)| server.to_owned()),
            access_index: access.map_or(0, |(_, index, _)| index),
            access_total: access.and_then(|(_, _, total)| total),
            run_bottom_access: self
                .run
                .as_ref()
                .is_some_and(|r| matches!(r.spec.extra_access, trace7_cards::Access::Bottom)),
            ordering: !self.corp_instructions().is_empty()
                || self.run.as_ref().is_some_and(|r| r.order_key().is_some())
                || matches!(self.runner_pending, Some(runner::Pending::Order { .. })),
            mission: self.mission.is_some(),
            heist: self.heist.is_some(),
            side: seat,
            active: self.active,
            turn: self.turn,
            phase: self.phase_name(),
            window: self.window(),
            corp: b.player_stats(Corp),
            runner: b.player_stats(Runner),
            hand: self
                .player(seat)
                .hand
                .iter()
                .map(|p| b.observed(p, Zone::Hand))
                .collect(),
            rig: self
                .rig
                .iter()
                .filter(|p| p.host.is_none())
                .map(|p| b.observed(p, Zone::Installed))
                .collect(),
            servers: self
                .servers
                .iter()
                .map(|s| Server {
                    id: s.id.clone(),
                    marked: self.runner_state.mark.as_ref() == Some(&s.id),
                    root: s
                        .root
                        .iter()
                        .filter(|p| p.host.is_none())
                        .map(|p| b.observed(p, Zone::Installed))
                        .collect(),
                    ice: s
                        .ice
                        .iter()
                        .map(|p| b.observed(p, Zone::Installed))
                        .collect(),
                })
                .collect(),
            offers: menu.iter().map(|a| b.observed_offer(a)).collect(),
            run: b.run_state(),
            central_runs,
            accessing,
            focus,
            trace,
            psi,
            suggested_funding: self
                .funding
                .as_ref()
                .and_then(|f| f.suggested(self).first().copied())
                .map(i64::from),
        })
    }
}
