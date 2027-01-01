//! Materialize public state and the acting seat's own cards. Project only
//! the values used for decisions and forget the engine handles at this boundary.
use super::*;
use crate::{
    Effect, Kind, Phase, Piece, definition, run, runner,
    visibility::{Board, Zone, replacement},
};
use Side::{Corp, Runner};

struct Projection<'a> {
    board: Board<'a>,
    status: run::Suppression<'a>,
    installed_children_possible: bool,
}

impl<'a> std::ops::Deref for Projection<'a> {
    type Target = Board<'a>;

    fn deref(&self) -> &Self::Target {
        &self.board
    }
}

impl<'a> Projection<'a> {
    fn new(g: &'a Game, seat: Side) -> Self {
        let status = run::Suppression::new(g);
        // The seat may still see an installation detached from the physical
        // rig. Use the ordinary staged child walk whenever a removal is pending.
        let installed_children_possible = status.has_hosts()
            || !g.runner_state.staged_heap.is_empty()
            || g.servers
                .iter()
                .any(|s| s.root.iter().any(|p| p.host.is_some()));
        Self {
            board: Board { g, seat },
            status,
            installed_children_possible,
        }
    }

    fn own_hand(&self) -> Vec<Card> {
        let mut hand = Vec::with_capacity(self.g.player(self.seat).hand.len());
        hand.extend(
            self.hand(self.seat)
                .flatten()
                .map(|p| self.observed(p, Zone::Hand)),
        );
        hand
    }

    fn uses(&self, p: &Piece) -> Vec<bool> {
        limits::visible(self.g, p, self.seat)
            .map(|(_, used)| used)
            .collect()
    }

    fn counters(&self, p: &Piece) -> Counters {
        Counters {
            agenda: p.agenda.into(),
            credit: p.credits.into(),
            power: p.power.into(),
            virus: p.virus.into(),
            advancement: p.advancement.into(),
        }
    }

    // Call only for a visible face. A remembered print on a hidden
    // installation does not reveal its current advancement requirement.
    fn visible_requirement(&self, p: &Piece) -> Option<i64> {
        (p.id.card().kind == Kind::Agenda).then(|| self.g.requirement(p).into())
    }

    // Filtering out hosted copies loses the iterator's exact size. Reserve
    // from the pile before projecting the independent installs.
    fn installations<'p>(&self, pieces: impl Iterator<Item = &'p Piece>) -> Vec<Card> {
        let mut cards = Vec::with_capacity(pieces.size_hint().0);
        cards.extend(
            pieces
                .filter(|p| p.host.is_none())
                .map(|p| self.observed(p, Zone::Installed)),
        );
        cards
    }

    fn holdings(&self, p: &Piece, host_zone: Zone) -> impl Iterator<Item = Card> {
        self.held_children(p).map(move |q| {
            let mut card = self.observed(q, Zone::Hand);
            card.hosted_condition = self.held_condition(q, host_zone);
            card.orientation = Some(if q.faceup {
                Orientation::Faceup
            } else {
                Orientation::Facedown
            });
            card
        })
    }

    fn observed(&self, p: &Piece, zone: Zone) -> Card {
        let g = self.g;
        let installed = zone == Zone::Installed;
        let mut card = Card {
            uid: g.handle(p),
            hosted_side: p.host.map(|_| p.id.card().side),
            orientation: installed.then_some(if p.rezzed || p.faceup {
                Orientation::Faceup
            } else {
                Orientation::Facedown
            }),
            facedown_in_archives: zone == Zone::Discard && p.id.card().side == Corp && !p.faceup,
            counters: self.counters(p),
            ..Card::default()
        };
        if installed && self.installed_children_possible {
            card.hosted.extend(
                self.installed_children(p)
                    .map(|q| self.observed(q, Zone::Installed)),
            );
        }
        if matches!(zone, Zone::Installed | Zone::Scored | Zone::CorpScored) && !g.hosted.is_empty()
        {
            card.held = self
                .holdings(p, zone)
                .filter_map(|child| {
                    // Active operation text belongs with installed defenders.
                    // A faceup copy in storage is still an inactive holding.
                    if installed
                        && child.hosted_condition.is_some()
                        && child.id.is_some_and(|id| id.card().kind == Kind::Operation)
                    {
                        card.hosted.push(child);
                        None
                    } else {
                        Some(child)
                    }
                })
                .collect();
        }
        if self.visible(p, zone) {
            card.id = Some(p.id);
        } else {
            card.seen_id = self.remembered_print(p, zone);
        }
        if installed
            && card
                .id
                .or(card.seen_id)
                .is_some_and(|id| id.card().side.is_corp())
        {
            card.trash_cost = g.trash_cost(p);
            card.trash_blocked = g.runner_trash_blocked(p);
        } else if installed && card.id.is_some() && p.faceup {
            card.access_tool_grip = g.access_tool_grip(p);
            let text = g.ability_print(p);
            card.borrowed_print = (text != p.id).then_some(text);
        }
        if card.id.is_none() {
            return card;
        }
        card.rezzed = p.rezzed;
        card.cannot_score = g.cannot_score(p.uid);
        if p.id.card().kind == Kind::Agenda {
            let requirement = g.advancement_requirement(p);
            card.advancement = Some(requirement.total().into());
            if self.seat == Corp && definition(p.id).is_some_and(|d| d.requirement.is_some()) {
                card.variable_requirement = Some(requirement);
            }
        }
        if installed || matches!(zone, Zone::Scored | Zone::CorpScored | Zone::Identity) {
            card.used = self.uses(p);
            card.encounter_subtype_spent = p.used == Some(self.g.serial)
                && definition(p.id).is_some_and(|d| d.encounter_subtype_fee.is_some());
        }
        if !installed {
            if matches!(zone, Zone::CorpScored | Zone::Scored) {
                card.score_value = p.score_value;
                card.score_points = self.score_points(p, zone);
            }
            if zone == Zone::CorpScored {
                card.marked_server = g
                    .chosen_servers
                    .iter()
                    .find_map(|(uid, name)| (*uid == p.uid).then(|| name.clone()));
            }
            return card;
        }
        // Host blanking affects both storage offers and the public status.
        card.suppressed = self.status.suppressed(p.uid);
        card.expires_after_discard =
            self.seat == Runner && g.runner_state.expiring_installs.contains(&p.uid);
        card.returns_to_stack = self.seat == Runner
            && g.runner_state
                .return_programs
                .iter()
                .any(|&(_, uid)| uid == p.uid);
        let rule = definition(p.id);
        if p.faceup && p.id.card().side == Runner && p.id.card().has_subtype("icebreaker") {
            card.pump_profile = Some(g.pump_profile(p));
        }
        if self.seat == Corp
            && g.active == Corp
            && !card.suppressed
            && let Some(refund) = rule.and_then(|d| d.repeat_refund())
        {
            card.refund = g.refund_window(p.handle, refund);
        }
        if p.id.card().side == Runner {
            if p.faceup
                && !card.suppressed
                && let Some(route) = rule.and_then(|d| d.run_notes.redirect)
                && route.stealth() > 0
            {
                card.redirect_funding = crate::pay::RedirectFunding::quote(g, p, *route);
            }
            if rule.is_some_and(|d| {
                d.modifiers.iter().any(|m| {
                    matches!(
                        m,
                        trace7_cards::Modifier::StealthPump(_)
                            | trace7_cards::Modifier::MixedStealthPump { .. }
                    )
                }) || d.abilities.iter().any(|a| a.stealth_break().is_some())
            }) {
                card.stealth = crate::pay::stealth(g, p.uid).into();
            }
            if self.seat == Runner && !card.suppressed {
                use crate::runner::holding;
                if p.faceup
                    && let Some(d) = rule
                {
                    card.access_funding = crate::pay::AccessFunding::quotes(g, p, d);
                }
                if rule.is_some_and(|d| d.storage.is_some()) {
                    card.stored_count = g.stored_cards(p.uid).count();
                }
                let programs = |(q, price): (&Piece, i16)| {
                    (q.id.card().side == Runner && q.id.card().kind == Kind::Program)
                        .then_some((q.id, price))
                };
                if holding::storage_install(p).is_some() {
                    card.stored
                        .extend(holding::install_offers(g, p, 0).filter_map(programs));
                }
                if let Some(rebate) =
                    rule.and_then(|d| d.abilities.iter().find_map(|a| a.release_discount()))
                {
                    card.stored.extend(
                        holding::release_offers(g, p.uid, rebate)
                            .filter(|(q, _)| q.id.card().side == Runner)
                            .map(|(q, price)| (q.id, price)),
                    );
                }
            }
            card.marked_server = match rule.and_then(|d| d.alternative_breach) {
                Some(trace7_cards::AlternativeBreach::GainFirstChosen(_)) => {
                    // A forced success can finish without another Runner
                    // prompt. Quote only a still-available first success.
                    g.chosen_breach_server(p)
                        .filter(|site| !g.this_turn.successful.servers().iter().any(|s| s == *site))
                        .map(str::to_owned)
                }
                _ => g.locked_server(p).map(|(id, _)| id.to_owned()),
            };
            card.declared = g.declared_class(p);
            card.marked_ice = g
                .runner_state
                .marked_ice
                .iter()
                .find(|(source, _)| *source == p.uid)
                .and_then(|(_, uid)| *uid)
                .and_then(|uid| {
                    g.servers
                        .iter()
                        .flat_map(|s| &s.ice)
                        .find(|ice| ice.uid == uid)
                })
                .map(|ice| g.handle(ice));
            if p.faceup
                && rule.is_some_and(|d| {
                    d.modifiers
                        .contains(&trace7_cards::Modifier::OneRunPerServer)
                })
            {
                card.blocked_servers = g.blocked_servers(p.uid).collect();
            }
        }
        if self.seat == Corp {
            if installed
                && p.id.card().kind == Kind::Asset
                && let Some((ability, slots)) =
                    crate::definition(p.id).and_then(|d| d.archive_recovery())
                && g.can_pay_ability(p, ability)
                && let Some(rez) = if p.rezzed {
                    Some(0)
                } else {
                    g.discounted_rez_cost(p, 0)
                }
            {
                card.archive_recovery = Some(super::ArchiveRecovery {
                    slots,
                    rez,
                    draws: if p.rezzed {
                        0
                    } else {
                        trace7_cards::economy::rez_draws(p.id)
                    },
                });
            }
            card.rez_cost = match p.id.card().kind {
                Kind::Ice => g.ice_rez_cost(p),
                Kind::Asset | Kind::Upgrade if installed => g.root_rez_cost(p),
                _ => None,
            }
            .map(i64::from);
        }
        card.installed_this_turn =
            p.id.card().side == self.seat && g.serial != 0 && p.installed == g.serial;
        card.strength = self
            .strength(
                p,
                zone,
                |source, amount| {
                    use run::BoostDuration::*;
                    match source.duration() {
                        // A continuous reduction while this ice is being
                        // encountered applies again on the next encounter.
                        Some(Encounter)
                            if matches!(source, run::StrengthSource::Contributor(..))
                                && p.id.card().kind == Kind::Ice => {}
                        Some(Encounter) => {
                            card.encounter_strength += i64::from(amount);
                            card.temporary_strength += i64::from(amount);
                        }
                        Some(Run) => card.temporary_strength += i64::from(amount),
                        Some(Turn) => card.turn_strength += i64::from(amount),
                        _ => {}
                    }
                },
                Some(&mut card.encounter_delta),
            )
            .map(i64::from);
        let Some(ice) = rule.and_then(|d| d.ice) else {
            return card;
        };
        card.modified_ice_types = g.modified_ice_types(p);
        let live = g
            .run
            .as_ref()
            .map(|r| r.displayed_encounter())
            .filter(|r| r.ice == Some(p.uid));
        if live.is_some() || p.rezzed && g.runner_state.turn_effects.primary_types.contains(&p.uid)
        {
            card.ice_types = Some(
                ["barrier", "code gate", "sentry"]
                    .into_iter()
                    .filter(|t| g.ice_has_type(p, t))
                    .collect(),
            );
        }
        let capacity = live.map_or(ice.subs.len(), |r| r.subs.len());
        card.subs.reserve_exact(capacity);
        card.subs
            .extend(self.observed_rows(p, live, card.suppressed));
        card
    }
}

impl Board<'_> {
    /// A row-targeting offer only needs the chosen instruction. Preserve the
    /// same visibility check as the board and evaluate all its predecessors.
    pub(super) fn observed_row(&self, uid: crate::Uid, index: usize) -> Option<Row> {
        let p = self.g.piece(uid)?;
        if !self.visible(p, Zone::Installed) {
            return None;
        }
        definition(p.id)?.ice?;
        let live = self
            .g
            .run
            .as_ref()
            .map(|r| r.displayed_encounter())
            .filter(|r| r.ice == Some(uid));
        self.observed_rows(p, live, self.g.suppressed(uid))
            .nth(index)
    }

    fn observed_rows<'a>(
        &'a self,
        p: &'a Piece,
        live: Option<&'a run::Run>,
        suppressed: bool,
    ) -> impl Iterator<Item = Row> + 'a {
        let g = self.g;
        // A previous unresolved instruction may still change the condition.
        // Only resolve a stop now if every live predecessor is itself a
        // pure stop. Keep speculative prices separate from a live safe-to-fire flag.
        let blocked = !suppressed
            && crate::definition(p.id).is_some_and(|d| d.blocks_sub_spending(g.threat()));
        run::displayed_subroutines(g, p).scan(true, move |stable, (slot, sub)| {
            let sub = if blocked { sub.without_spending() } else { sub };
            let prevented = live.is_some_and(|r| r.row_end_prevented(slot));
            let status = live.and_then(|r| r.subs.get(slot?));
            let replaces = slot.and_then(|i| replacement(g, p, i));
            let mut row = Row::visible(p.id, sub, replaces.map(|r| u16::from(r.net)));
            if let Some(status) = status {
                row.granted = status.granted;
                row.broken = status.broken;
                row.fired = status.fired;
            }
            // Keep the unresolved terms while the Corp is choosing. After
            // declaration, consult the current subtypes again on each view.
            if row.effect.requires_subtype.is_some()
                && g.ice_types.iter().any(|(uid, _)| *uid == p.uid)
            {
                row.resolve_subtype(|kind| g.ice_has_type(p, kind));
                if prevented && row.effect.end.is_some() {
                    row.effect.end = None;
                    row.passage = row::Passage::Other;
                }
            }
            use trace7_cards::Subroutine::{EndIf, EndRun};
            if *stable
                && replaces.is_none()
                && let EndIf(test) = sub.instruction
            {
                let active = test.met(g.stats());
                if live.is_some() {
                    row.resolve_stop(active);
                } else if !active {
                    // A speculative price can ignore this row, while the
                    // permanent board still displays its conditional stop.
                    row.passage = row::Passage::Dormant;
                }
            }
            // Price a stop the Corp can copy from public ice, without
            // relabelling the printed instruction or discarding its copy flag.
            if replaces.is_none()
                && !prevented
                && let trace7_cards::Subroutine::Copy(scope) = sub.instruction
                && run::can_copy_stop(g, p.uid, scope)
            {
                row.effect.end = Some("run");
                row.passage = row::Passage::EndRun;
            }
            row.displayed_end &= !prevented;
            if prevented && matches!(sub.instruction, EndRun | EndIf(_)) && replaces.is_none() {
                row.resolve_stop(false);
            }
            if row.unresolved()
                && (replaces.is_some() || !matches!(sub.instruction, EndIf(_) | EndRun))
            {
                *stable = false;
            }
            Some(row)
        })
    }
}

impl Projection<'_> {
    fn player_stats(&self, owner: Side) -> Player {
        let g = self.g;
        let p = g.player(owner);
        let zone = if owner == Corp {
            Zone::CorpScored
        } else {
            Zone::Scored
        };
        let visible_hand = if self.seat == owner {
            Vec::new()
        } else {
            self.hand(owner)
                .flatten()
                .map(|q| self.observed(q, Zone::Revealed))
                .collect()
        };
        // Even the allocation must not reveal cards still pending a heap replacement.
        let mut discard = if owner == Runner && !g.runner_state.staged_heap.is_empty() {
            Vec::new()
        } else {
            Vec::with_capacity(p.discard.len())
        };
        discard.extend(self.discard(owner).map(|q| self.observed(q, Zone::Discard)));
        let mut stats = Player {
            identity: Some(p.identity.id),
            identity_handle: g.handle(&p.identity),
            identity_held: self.holdings(&p.identity, Zone::Identity).collect(),
            identity_counters: self.counters(&p.identity),
            identity_used: self.uses(&p.identity),
            encountered: owner == Runner && g.runner_state.this_turn.encounter_count > 0,
            opening_extras: if owner == Runner && self.seat == owner {
                g.runner_state.opening_extras.clone()
            } else {
                Vec::new()
            },
            net_selection_used: owner.is_corp()
                && g.runner_state.this_turn.suffered_net == Some(g.serial),
            face: p.identity.face,
            limit: g.hand_limit(owner) as i64,
            scored: p.scored.iter().map(|q| self.observed(q, zone)).collect(),
            forfeit_substitutes: if owner == Corp {
                g.forfeit_substitutes().count()
            } else {
                0
            },
            other: self
                .off_board(owner)
                .map(|(q, disposition)| self.observed(q, disposition.zone()))
                .collect(),
            visible_hand,
            discard,
            active_identity: (!self.status.suppressed(p.identity.uid)).then_some(p.identity.id),
            active_current: g.current(owner).map(|card| g.ability_print(card)),
            credits: p.credits.into(),
            clicks: self.clicks(owner).into(),
            points: p.points.into(),
            goal: g.goal_for(owner).into(),
            deck: self.deck_count(owner) as i64,
            hand_size: p.hand.len() - usize::from(self.reserved(owner).is_some()),
            core: p.core,
            ..Player::default()
        };
        // Pending installations are faceup but never count as active rig
        // cards. Their destination is available from the same inventory.
        if owner == Runner {
            stats.other.extend(
                self.placements()
                    .map(|(piece, _)| self.observed(piece, Zone::Revealed)),
            );
        }
        match owner {
            Corp => {
                if self.seat == Corp
                    && g.active == Corp
                    && let Some(history) = &g.this_turn.repeats
                {
                    use crate::corp::history::Repeat;
                    stats.distinct_actions =
                        g.distinct_actions(history.len()).then(|| DistinctActions {
                            count: history.len(),
                            credit: history.contains(&Repeat::Credit),
                            draw: history.contains(&Repeat::Draw),
                            install: history.contains(&Repeat::Install),
                            advance: history.contains(&Repeat::Advance),
                            operation: history.contains(&Repeat::Play),
                            restricted: g.this_turn.distinct_action_from.is_some(),
                        });
                }
                stats.bad_pub = g.bad_pub.into();
                stats.scored_this_turn = g.this_turn.scored_points.into();
                stats.installed_hq = self.seat == Corp && g.this_turn.installed_hq;
                stats.installed_any = self.seat == Corp && g.corp_installed_this_turn();
                stats.last_successful_run =
                    self.seat == Corp && g.active == Corp && g.last_runner.succeeded();
            }
            Runner => {
                stats.ran_this_turn = g.active == Runner && !g.this_turn.ran.is_empty();
                stats.passage.trashed_own = g.runner_state.this_turn.trashed_own == Some(g.serial);
                stats.passage.first_boost = if !g.extends_first_increase() {
                    FirstBoost::Absent
                } else if g.runner_state.this_turn.increased_breaker {
                    FirstBoost::Used
                } else {
                    FirstBoost::Available
                };
                stats.passage.trashed_corp = g.this_turn.trashed_corp;
                stats.passage.outside_trash_cost = g
                    .runner_sources_in(g.runner.hand.len(), std::iter::empty())
                    .map(|(_, changes)| changes.trash_cost)
                    .sum();
                stats.passage.first_action_run = g.active == Runner
                    && if g.run.is_some() {
                        g.this_turn.first_action_open && g.active_run().is_some()
                    } else {
                        !g.this_turn.acted
                    };
                stats.trash_resource_price = Some(g.trash_resource_price().into());
                stats.successful_run = g.active == Runner && !g.this_turn.successful.is_empty();
                stats.prices = crate::runner::RunnerPrices::observe(g);
                stats.trashable_access = g.trashable_access_visible_to(self.seat);
                if g.active == Runner || g.run.is_some() {
                    stats.passage.breached_hq = g.this_turn.breached.iter().any(|s| s == "hq");
                    stats.passage.next_pile_access = g.next_pile_access();
                    stats.passage.turn_pile_access = g.turn_effects.central_extra_access;
                }
                if self.seat == Runner {
                    stats.remove_tag_price = Some(g.remove_tag_price().into());
                    stats.basic_draw_rewards = runner::basic_draw_rewards(g);
                    let limit = g.runner_draw_limit();
                    stats.draw_limit = (limit != usize::MAX).then_some(limit);
                    stats.passage.ice_rezzed = g.runner_state.this_turn.rezzed_ice.any();
                    stats.passage.outer_ice_block =
                        g.runner_state.turn_effects.outer_ice_block == Some(g.serial);
                    stats.passage.ice_modifiers = g
                        .rig_ice_modifiers()
                        .chain(g.corp_ice_modifiers().map(|(p, term)| (p, None, term)))
                        .map(|(p, site, term)| IceModifier {
                            source: g.handle(p),
                            server: site.map(str::to_owned),
                            term,
                        })
                        .collect();
                    stats.passage.click_gains = g.run_click_gains();
                    stats.passage.lost_click_in_run =
                        g.runner_state.lost_click_in_run == Some(g.serial);
                }
                // Identity, active current and rezzed root fees are public.
                stats.passage.charges = g
                    .servers
                    .iter()
                    .filter_map(|site| run::fees::forecast(g, site))
                    .collect();
                stats.passage.printed_ice_locks = g
                    .printed_ability_locks()
                    .map(|(_, rule)| rule.subtype)
                    .collect();
                // Both sides saw which encounters opened, including bypasses.
                stats.passage.encounters = g.run.as_ref().map_or(0, |r| r.run_effects().encounters);
                stats.pending_net = g.pending_net();
                stats.tags = p.tags.into();
                stats.additional_tags = g.additional_tags().into();
                stats.always_tagged = g.always_tagged();
                stats.link = runner::link(g).into();
                stats.stolen_last_turn = g.last_runner.stolen_points.into();
                stats.stolen_from.clone_from(&g.observed.stolen_from);
                let (used, limit) = runner::memory::visible(self);
                stats.memory = used.into();
                stats.max_memory = limit.into();
                stats.memory_supply = runner::memory::Supply::outside(g);
            }
        }
        stats
    }

    /// Only the slot and active, face-up server modifiers affect this
    /// bonus. No name or printed restriction from a hidden ice is read.
    fn ice_slot(&self, p: &Piece, mut card: Card) -> Card {
        card.virtual_advancement = self.g.advancement(p).saturating_sub(p.advancement);
        card
    }

    fn run_state(&self) -> Option<Run> {
        let g = self.g;
        let live = g.run.as_ref()?;
        if live.is_interruption() && live.breach.single_access {
            return None;
        }
        let r = live.displayed();
        let encounter = live.displayed_encounter();
        let ahead = r.ice_ahead(g);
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
            breaker_tax: r.run_effects().breaker_tax,
            asset_trash_tax: g
                .active_run()
                .map_or(0, |attack| attack.run_effects().asset_trash_tax),
            break_locks: r
                .run_effects()
                .break_locks
                .iter()
                .filter_map(|lock| lock.public_target(g))
                .map(|p| g.handle(p))
                .collect(),
            instruction: source.map(|_| r.spec),
            rezzed_on_approach: encounter
                .ice
                .is_some_and(|uid| encounter.rezzed_on_approach.contains(&uid)),
            source_handle: source.map(|p| g.handle(p)),
            virus_access: source.and_then(|_| r.virus_access(g)),
            phase: live.displayed_phase().name(),
            source: source.map(|p| p.id),
            server: r.server.clone(),
            position: r.position,
            temporary: encounter.temporary_ice().is_some(),
            ice_ahead: if r.is_interruption() { 0 } else { ahead },
            ice: encounter
                .ice
                .and_then(|uid| g.piece(uid))
                .map(|p| self.ice_slot(p, self.observed(p, Zone::Installed))),
            central_access: r.central_bonuses(),
            no_access: g.access_closed(),
            no_steal: live.steal_locked(),
            prevent_success: r.run_effects().prevent_success,
            broke_subroutine: r.run_effects().broke_subroutine
                || encounter.subs.iter().any(|row| row.broken),
            no_spend: r.run_effects().no_spend,
            credits: r.displayed_credits(g).into(),
        })
    }

    fn decision_focus(&self, p: &Piece) -> Card {
        let (zone, _) = self.focus_zone(p);
        self.observed(p, zone)
    }

    /// An access can name a copy already on the seat's board. Reuse its
    /// public handle so the policy counts the focus and that slot once.
    /// An access alone never grants a persistent handle for a hidden copy.
    fn access_focus(&self, p: &Piece) -> Card {
        let g = self.g;
        let installed = g.installed().any(|q| q.uid == p.uid);
        let linked = installed
            // During an agenda's steal reaction the accessed copy has
            // already moved to a public score area. Link that copy only.
            || (p.faceup && g.runner.scored.iter().any(|q| q.uid == p.uid))
            // A replacement breach may already have revealed the copy and
            // set it aside before access. Do not create a second face for it.
            || self.off_board(Corp).any(|(q, zone)| {
                q.uid == p.uid && self.visible(q, zone.zone())
            })
            || self
                .discard(Corp)
                .any(|q| q.uid == p.uid && self.visible(q, Zone::Discard))
            || (self.hand_visible(Corp)(p) && g.corp.hand.iter().any(|q| q.uid == p.uid));
        Card {
            uid: if linked { g.handle(p) } else { "access".into() },
            // A paid access trigger prices this copy's counters. Use the
            // same seat-visible projection as its installed board slot.
            counters: if installed {
                self.counters(p)
            } else {
                Default::default()
            },
            id: Some(p.id),
            advancement: self.visible_requirement(p),
            ..Default::default()
        }
    }
}

impl Game {
    /// The trusted match wrapper passes the menu already authorized for this
    /// revision. Returning an error for observers prevents crossed-seat reads.
    pub fn observe(&self, seat: Side, menu: &[Action]) -> Result<Observation, String> {
        if self.side != seat || self.is_finished() {
            return Err("No acting decision for this seat".into());
        }
        let b = Projection::new(self, seat);
        // The displayed ice can also appear in a server and in the current
        // decision. Share only the same seat's installed projection for that
        // physical copy. A suspended run may display a different encounter.
        let run = b.run_state();
        let pending_run = match &self.runner_pending {
            Some(
                runner::Pending::Route { spec, .. }
                | runner::Pending::RunToll { spec, .. }
                | runner::Pending::ScoreToll { spec, .. },
            ) if seat == Runner && self.phase == Phase::Runner => Some(*spec),
            _ => None,
        };
        let displayed = self
            .run
            .as_ref()
            .and_then(|r| r.displayed_encounter().ice)
            .zip(run.as_ref().and_then(|r| r.ice.as_ref()));
        let installed = |p: &Piece| match displayed {
            Some((uid, seen)) if uid == p.uid => seen.clone(),
            _ => b.observed(p, Zone::Installed),
        };
        let mut trace = None;
        let mut psi = None;
        let mut focus = None;
        let mut name_purpose = None;
        if self.funding.is_none()
            && self.prevention.is_none()
            && self.phase == Phase::Choice
            && let Some(prompt) = self.prompt
        {
            if let Effect::Resolve(event) = prompt.effect
                && menu.iter().any(|a| matches!(a, Action::Name(_)))
                && let Ok(trace7_cards::behavior::Decision::Name { hint, .. }) =
                    self.decision_for(prompt.source, event)
            {
                use trace7_cards::behavior::Naming;
                name_purpose = match hint {
                    Naming::Archives => Some(PickPurpose::NameDiscard),
                    Naming::Heap => Some(PickPurpose::NameHeap),
                    Naming::ArchivesExceptSource => Some(PickPurpose::NameArchives),
                    _ => None,
                };
            }
            // A played card may remain in resolution until the entire
            // effect (including another run or a bid) finishes.
            focus = self
                .piece(prompt.source)
                .or_else(|| {
                    self.player(seat)
                        .resolving
                        .iter()
                        .find(|p| p.uid == prompt.source)
                })
                .filter(|p| p.faceup || p.rezzed || p.id.card().side == seat)
                .map(|p| b.decision_focus(p));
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
                        exit_returns: self
                            .run
                            .as_ref()
                            .map_or(0, |r| r.run_effects().stack_exit.len()),
                    })
                }
                Effect::Trace(bid) => {
                    let rule = crate::trace::rule(self, prompt.source, bid);
                    trace = Some(Trace {
                        runner_first: bid.runner_first,
                        empty_stake: focus.as_ref().and_then(|p| p.id).is_some_and(|id| {
                            id.card().kind == Kind::Operation
                                && self.piece(prompt.source).is_some_and(|p| {
                                    definition(id).is_some_and(|d| {
                                        crate::corp_extra::selection::empty_trace(self, p, d)
                                    })
                                })
                        }),
                        single_tag: focus.is_some() && rule.is_some_and(|r| r.single_tag()),
                        repeat_at: rule.and_then(|r| r.repeat_at).map(i64::from),
                        restrict_access: rule
                            .is_some_and(|r| r.success.contains(&Effect::AccessOnlySource)),
                        base: bid.base.into(),
                        link: crate::trace::link(self, bid).into(),
                        corp: bid.corp.map(i64::from),
                        runner: bid.runner.map(i64::from),
                    })
                }
                _ => {}
            }
        }
        if let Some(p) = b.rd_focus() {
            // The option discloses the top card, never a persistent deck handle.
            focus = Some(Card {
                uid: "top".into(),
                id: Some(p.id),
                ..Default::default()
            });
        }
        if self.phase == Phase::Replace
            && seat == Corp
            && let Some(offer) = &self.replacement
        {
            focus = self.piece(offer.uid).map(|p| b.decision_focus(p));
        }
        if self.phase == Phase::Runner {
            focus = self
                .runner_pending
                .as_ref()
                .and_then(|pending| pending.decision_focus(self, seat))
                .map(|p| b.decision_focus(p));
        }
        if self.phase == Phase::Run
            && let Some(r) = self.run.as_ref().filter(|r| {
                matches!(
                    r.phase,
                    run::Window::ApproachCost
                        | run::Window::AccessCost
                        | run::Window::Break
                        | run::Window::LeaveIce
                        | run::Window::JackOutOrDamage(_)
                        | run::Window::SufferDamage
                        | run::Window::SelectTrash
                        | run::Window::Install
                        | run::Window::CorpToll
                        | run::Window::CostCards
                        | run::Window::CopyIce(_)
                        | run::Window::CopyRow
                        | run::Window::Pick(_)
                        | run::Window::Bypass
                )
            })
        {
            focus = r
                .focus
                .or(r.ice)
                .and_then(|uid| self.piece(uid))
                .filter(|p| b.visible(p, Zone::Installed))
                .map(installed);
        }
        if self.phase == Phase::Run
            && seat == Corp
            && let Some(r) = self
                .run
                .as_ref()
                .filter(|r| r.phase == run::Window::InstallAt)
        {
            focus = r
                .installing
                .and_then(|uid| self.piece(uid))
                .filter(|p| p.id.card().side == Corp)
                .map(|p| b.decision_focus(p));
        }
        if self.phase == Phase::Run
            && seat == Runner
            && let Some(r) = self
                .run
                .as_ref()
                .filter(|r| matches!(r.phase, run::Window::OtherRoot | run::Window::GripCost))
        {
            focus = r
                .focus
                .or(r.source)
                .and_then(|uid| {
                    self.piece(uid)
                        .or_else(|| self.runner.resolving.iter().find(|p| p.uid == uid))
                })
                .filter(|p| p.id.card().side == Runner)
                .map(|p| b.decision_focus(p));
        }
        let accessed = run::viewed_access(self, seat);
        let access = accessed.map(|p| self.access_position(p.uid));
        let accessing = accessed.map(|p| {
            // A rezzed installation is already public. Link its live effects
            // to this access without revealing a handle for a central draw.
            if p.rezzed && self.installed().any(|q| q.uid == p.uid) && b.visible(p, Zone::Installed)
            {
                installed(p)
            } else {
                Card {
                    id: Some(p.id),
                    uid: "access".into(),
                    ..Default::default()
                }
            }
        });
        if self.phase == Phase::Run
            && self
                .run
                .as_ref()
                .is_some_and(|r| r.phase == run::Window::Access)
            || self
                .prompt
                .is_some_and(|q| accessed.is_some_and(|p| p.uid == q.source))
        {
            focus = accessed.map(|p| b.access_focus(p));
        }
        // Funding can interrupt another decision. Show the payer exactly
        // the source or target in the current allocation, never the next
        // prompt's focus.
        if let Some(payment) = &self.funding {
            focus = if payment.focuses_access() {
                accessed.map(|p| b.access_focus(p))
            } else {
                payment
                    .focus(self)
                    .filter(|p| b.visible(p, Zone::Hand))
                    .map(|p| b.decision_focus(p))
            };
        } else if let Some(prevention) = &self.prevention {
            focus = prevention
                .selection
                .as_ref()
                .map(|s| s.source)
                .or(prevention.selected)
                .and_then(|uid| self.piece(uid))
                .filter(|p| b.visible(p, Zone::Installed))
                .map(installed);
        }
        let central_runs = if seat == Runner && self.active == Runner && self.heist.is_none() {
            ["hq", "rd", "archives"]
                .into_iter()
                .filter(|k| self.this_turn.successful.servers().iter().any(|s| s == *k))
                .map(String::from)
                .collect()
        } else {
            vec![]
        };
        let (run_events, run_event_count, psi_result) = self.observed_events();
        let mut reveals: Vec<_> = self
            .observed
            .grip
            .iter()
            .filter(|_| seat == Corp)
            .map(|id| Card {
                id: Some(*id),
                ..Default::default()
            })
            .collect();
        // Older positions may remember a whole grip in its original order.
        reveals.sort_by_key(|p| p.id.map(crate::visibility::hand_order));
        let (suggested_funding, bonus_credit) = self.funding.as_ref().map_or((None, false), |f| {
            let advice = f.advice(self);
            (
                advice.split.first().copied().map(i64::from),
                f.bonus_credit(self, &advice),
            )
        });
        let mut runner = b.player_stats(Runner);
        runner.steal_limits = StealLimits::visible(
            self,
            accessed.map(|p| p.uid),
            run.as_ref().and_then(|r| r.source),
        );
        let mut observation = Observation {
            pool: PublicPool::observe(self),
            restrictions: simulation::restrictions(self),
            continuation: simulation::Continuation::observe(self, seat, &runner.passage),
            reveals,
            run_events,
            run_event_count,
            psi_result,
            corp_shuffles: self.observed.corp_shuffles,
            corp_draws: self.observed.corp_draws,
            stack: b.stack_observation(),
            hq_changes: if seat == Runner {
                self.observed.hq.clone()
            } else {
                self.observed.corp_looks.clone()
            },
            active_lockdown: self.lockdown().map(|card| self.ability_print(card)),
            access_server: access.map(|(server, _, _)| server.to_owned()),
            access_index: access.map_or(0, |(_, index, _)| index),
            access_total: access.and_then(|(_, _, total)| total),
            pending_run,
            pending_weakening: if seat == Runner && self.runner_pending.is_some() {
                self.pending_weakening()
            } else {
                0
            },
            run_bottom_access: self.run.as_ref().is_some_and(|r| r.bottom_access()),
            // A question can interrupt a run while multiple triggers remain.
            // Only the order decision itself lacks a single source.
            ordering: !self.corp_instructions().is_empty()
                || self.replacement_order().is_some()
                || self.phase == Phase::Run
                    && self.run.as_ref().is_some_and(|r| r.order_key().is_some())
                || matches!(self.runner_pending, Some(runner::Pending::Order { .. })),
            mission: self
                .mission_view()
                .map(crate::mission::MissionView::into_owned),
            heist: Raid::observe(self, seat),
            side: seat,
            active: self.active,
            turn: self.turn,
            phase: self.phase_name(),
            window: self.window(),
            corp: b.player_stats(Corp),
            runner,
            damage_attempts: self.runner_state.this_turn.damage_attempts,
            hand: b.own_hand(),
            rig: b.installations(b.rig()),
            servers: self
                .servers
                .iter()
                .map(|s| Server {
                    id: s.id.clone(),
                    lingering: self
                        .run
                        .iter()
                        .flat_map(|r| r.persistent_upgrades())
                        .filter(|(id, _)| id == &s.id)
                        .map(|(_, source)| source.print)
                        .collect(),
                    marked: self.runner_state.this_turn.mark.as_ref() == Some(&s.id),
                    root: b.installations(s.root.iter()),
                    ice: s.ice.iter().map(|p| b.ice_slot(p, installed(p))).collect(),
                })
                .collect(),
            offers: menu
                .iter()
                .map(|a| {
                    let mut offer = b.observed_offer(a);
                    if offer.trigger && offer.id.is_some() {
                        offer.trigger_part = self.trigger_part(menu, a);
                    }
                    offer.funding_bonus = bonus_credit && matches!(a, Action::Funding(1));
                    if matches!(a, Action::Name(_)) {
                        offer.pick_purpose = if self.prompt.is_some_and(|p| {
                            matches!(
                                p.effect,
                                Effect::RunnerPile(
                                    trace7_cards::selection::RunnerPile::CreateEvents
                                )
                            )
                        }) {
                            Some(PickPurpose::HostEvent)
                        } else {
                            name_purpose
                        };
                    }
                    offer
                })
                .collect(),
            run,
            central_runs,
            accessing,
            before_archive: self.prompt.and_then(|q| {
                let Effect::OfferArchiveRemoval { target, .. } = q.effect else {
                    return None;
                };
                if seat != Runner || self.phase != Phase::Choice {
                    return None;
                }
                self.corp
                    .discard
                    .iter()
                    .find(|p| p.uid == target && p.faceup)
                    .map(|p| p.id)
            }),
            focus,
            trace,
            psi,
            suggested_funding,
        };
        // A preview is a choice inside a paid window. A pass there and a
        // later reply to the trigger must have distinct decision addresses.
        // Only a menu that offers the shortcut may present its question.
        if observation.offers.iter().any(|o| o.early_answer) {
            if let Some(p) = b.approach_preview() {
                observation.phase = Phase::Choice.name();
                observation.focus = Some(b.observed(p, Zone::Installed));
            } else if let Some(q) = self.start_question()
                && let Some(p) = self.piece(q.source)
            {
                observation.phase = q.preview_phase();
                observation.focus = Some(b.observed(p, Zone::Installed));
            }
        }
        if seat == Runner {
            observation.mask_central_access(self, accessed);
        }
        observation.number_anonymous_copies(self, menu);
        Ok(observation)
    }
}

impl Observation {
    /// A sample or search can offer several copies of the same print.
    /// Number only the tied offers, in the sample or pile traversal. No
    /// other slot contributes, and the numbers cannot identify a card in
    /// a later menu. Never expose the physical handle or deck offset.
    fn number_anonymous_copies(&mut self, g: &Game, menu: &[Action]) {
        let uid = |i: usize| match menu[i] {
            Action::Select(uid)
            | Action::CorpChoice(crate::corp_extra::orders::Choice::Revealed(uid)) => Some(uid),
            _ => None,
        };
        for i in 0..self.offers.len() {
            let a = &self.offers[i];
            if !a.card_pick
                || a.id.is_none()
                || a.card.is_some()
                || a.alternative.is_some()
                || uid(i).is_none()
            {
                continue;
            }
            let ties =
                (i + 1..self.offers.len()).filter(|&j| self.offers[j] == *a && uid(j).is_some());
            let mut ties = ties.peekable();
            if ties.peek().is_none() {
                continue;
            }
            let player = g.player(a.id.unwrap().card().side);
            // A hand reveals a multiset. Use the same canonical copy order
            // as hand_choices, even when the caller permutes the menu.
            let hand: Vec<_> = crate::visibility::hand_targets(player.hand.iter()).collect();
            let copies = std::iter::once(i).chain(ties).map(|j| {
                g.selected
                    .iter()
                    .copied()
                    .chain(g.aside_pieces().map(|p| p.uid))
                    .chain(player.deck.iter().map(|p| p.uid))
                    .chain(hand.iter().copied())
                    .position(|candidate| Some(candidate) == uid(j))
                    .map(|position| (position, j))
            });
            let Some(mut copies) = copies.collect::<Option<Vec<_>>>() else {
                continue;
            };
            copies.sort_unstable_by_key(|&(position, _)| position);
            for (n, (_, j)) in copies.into_iter().enumerate() {
                self.offers[j].alternative = Some(Box::new(Alternative::PrintCopy(n)));
            }
        }
    }

    /// A Runner can count distinct revealed prints but cannot track HQ
    /// slots. Keep the current access and the same card in an offer linked
    /// only within this decision. Never give the policy a pile handle.
    fn mask_central_access(&mut self, g: &Game, accessed: Option<&Piece>) {
        let hand = &mut self.corp.visible_hand;
        if hand.is_empty() && accessed.is_none() {
            return;
        }
        let active = accessed
            .filter(|p| {
                g.corp
                    .hand
                    .iter()
                    .chain(&g.corp.deck)
                    .any(|q| q.uid == p.uid)
            })
            .map(|p| g.handle(p));
        let mut alias = |old: &str, new: &str| {
            for uid in self
                .focus
                .iter_mut()
                .map(|p| &mut p.uid)
                .chain(self.offers.iter_mut().filter_map(|o| o.card.as_mut()))
                .chain(self.run.iter_mut().filter_map(|r| r.source_handle.as_mut()))
            {
                if uid.as_str() == old {
                    new.clone_into(uid);
                }
            }
        };
        hand.sort_by_key(|p| {
            (
                p.id.map(crate::visibility::hand_order),
                Some(&p.uid) != active.as_ref(),
            )
        });
        for (i, card) in hand.iter_mut().enumerate() {
            let slot = format!("seen-{i}");
            alias(&card.uid, &slot);
            if Some(&card.uid) == active.as_ref() {
                if let Some(access) = &mut self.accessing {
                    access.uid.clone_from(&slot);
                }
                if let Some(psi) = &mut self.psi
                    && g.prompt
                        .is_some_and(|q| accessed.is_some_and(|p| p.uid == q.source))
                {
                    psi.uid.clone_from(&slot);
                }
            }
            card.uid = slot;
        }
        if let Some(old) = active {
            alias(&old, "access");
        }
    }
}
