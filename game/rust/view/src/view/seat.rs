//! Seat-visible state and questions have different owners. The browser
//! expects a flat object, so move each group into that shape exactly once.
//! Nested card and action payloads are already filtered by the adapter.
use super::*;

#[derive(Default)]
pub(super) struct DecisionView {
    pub phase: &'static str,
    pub prompt: Option<Message>,
    pub selection: SelectionView,
    pub focus: Value,
    pub reaction: Value,
    pub early_choice: Value,
    pub trace_bid: Value,
    pub psi_bid: Value,
    pub funding: Value,
    pub program_install: Value,
    pub prohibited_runs: Value,
}

#[derive(Default)]
pub(super) struct RunView {
    pub source: Value,
    pub current: Value,
    pub prior_access: Value,
}

impl DecisionView {
    fn write(self, out: &mut Value) {
        out["phase"] = self.phase.into();
        if let Some(prompt) = self.prompt {
            out["promptMessage"] = prompt.fields;
        }
        self.selection.write(out);
        for (key, data) in [
            ("focus", self.focus),
            ("reaction", self.reaction),
            ("earlyChoice", self.early_choice),
            ("funding", self.funding),
            ("traceBid", self.trace_bid),
            ("psiBid", self.psi_bid),
            ("programInstall", self.program_install),
            ("prohibitedRuns", self.prohibited_runs),
        ] {
            if !data.is_null() {
                out[key] = data;
            }
        }
    }
}

impl Board<'_> {
    pub(super) fn project(&self, menu: Option<&[Action]>) -> Value {
        let (g, seat) = (self.g, self.seat);
        let mut out = self.position();
        self.turn(&mut out);
        self.mode(&mut out);

        let mut decision = DecisionView {
            phase: if g.phase == Phase::Discard {
                "choice"
            } else {
                g.phase_name()
            },
            ..Default::default()
        };
        self.run_view(&mut out, &mut decision);
        pending::reaction(g, seat, &mut decision);
        if let Some(winner) = g.result() {
            outcome::project(g, winner, &mut out);
        } else {
            pending::start_intent(g, seat, &mut decision);
            pending::approach_intent(g, seat, &mut decision);
            if seat == g.side {
                if let Some(cost) = &g.funding {
                    funding::prompt(self, cost, &mut decision);
                } else if let Some(batch) = &g.prevention {
                    prevention::prompt(self, batch, &mut decision);
                } else {
                    self.decision(&mut decision);
                }
            }
            if let Some(menu) = menu {
                self.local_controls(menu, &mut out);
                if let Some(fields) = approach_hint(g, seat, menu) {
                    decision.selection.hint = Some(Message { fields });
                }
            }
        }
        decision.write(&mut out);
        if let Some(menu) = menu {
            // Standalone play starts with the default timing policy. A
            // recording has no stop preferences. The live server attaches
            // only the authenticated seat's settings when it opens a menu.
            out["stops"] = json!({});
            expose_order(g, seat, &mut out, menu.iter());
        }
        out
    }

    fn position(&self) -> Value {
        let (g, seat) = (self.g, self.seat);
        let mut out = json!({"side":seat,"turn":g.turn,"active":g.active,"decision":g.side,
            "actions":[],"log":[]});
        out["corp"] = self.player(Side::Corp);
        out["runner"] = self.player(Side::Runner);
        out["rig"] = self.installed(self.visibility().rig());
        out["servers"] = g.servers.iter().map(|s| {
            let mut site = json!({"id":s.id, "marked":g.runner_state.this_turn.mark.as_deref()==Some(&s.id), "label":server_label(&s.id)});
            if let Some(r) = &g.run {
                let upgrades: Vec<_> = r.persistent_upgrades().iter().filter(|(id,_)| id == &s.id).map(|(_,source)| source.print.name()).collect();
                if !upgrades.is_empty() { site["persistentUpgrades"] = upgrades.into(); }
            }
            site["root"]=self.installed(s.root_slots());
            site["ice"]=self.pile(&s.ice,Zone::Installed);
            site
        }).collect();
        if let Some(choices) = choices::project(g, seat) {
            out["choices"] = choices;
        }
        out
    }

    fn installed<'p>(&self, pieces: impl Iterator<Item = &'p Piece>) -> Value {
        pieces
            .filter(|p| p.host.is_none())
            .map(|p| self.face(p, Zone::Installed))
            .collect()
    }

    fn turn(&self, out: &mut Value) {
        let (g, seat) = (self.g, self.seat);
        out["holding"] = false.into();
        out["manualWindows"] = g.manual_windows[seat as usize].into();
        out["manualFunding"] = g.manual_funding[seat as usize].into();
        if seat == Side::Runner && g.runner_state.review_programs {
            out["reviewPrograms"] = true.into();
        }
        if let Some(window) = g.decision_window() {
            out["window"] = window.into();
        }
        if !g.archives_revealed().is_empty() {
            out["archivesRevealed"] = g
                .archives_revealed()
                .iter()
                .map(|&(id, handle)| json!({"id":id,"uid":g.public_handle(handle)}))
                .collect();
        }
        if seat != g.active {
            return;
        }
        if seat == Side::Runner && g.heist.is_none() {
            out["centralRuns"] = ["hq", "rd", "archives"]
                .into_iter()
                .filter(|k| g.this_turn.successful.servers().iter().any(|s| s == *k))
                .map(Value::from)
                .collect();
            if !g.this_turn.successful.is_empty() {
                out["successfulRun"] = true.into();
            }
        } else if seat == Side::Corp && g.last_runner.succeeded() {
            out["lastSuccessfulRun"] = true.into();
        }
    }

    fn mode(&self, out: &mut Value) {
        let (g, seat) = (self.g, self.seat);
        if let Some(approach) = g.puzzle_approach(seat) {
            out["puzzleApproach"] = approach.into();
        }
        if let Some(progress) = g.objective.as_ref().and_then(|o| o.progress(seat)) {
            out["puzzleCount"] = progress.into();
        }
        if let Some(raid) = g.heist_view(seat == Side::Runner) {
            out["heist"] = json!(raid);
        }
        if let Some(mission) = g.mission_view() {
            out["mission"] = json!(mission);
        }
    }

    fn run_view(&self, out: &mut Value, decision: &mut DecisionView) {
        let (g, seat) = (self.g, self.seat);
        let rows = cascades::project(g);
        if !rows.is_empty() {
            out["cascades"] = Value::Array(rows);
        }
        if let Some(intent) = g.movement_choice(seat) {
            out["movementChoice"] = json!(intent);
        }
        if let Some(batch) = g.incoming_damage() {
            out["incomingDamage"] = prevention::incoming(g, seat, batch);
        }
        let access = run::viewed_access(g, seat);
        let deferred = if seat == Side::Runner {
            g.deferred_archives_count()
        } else {
            0
        };
        if deferred > 0 && seat == g.side {
            let key = if deferred == 1 {
                "{0} other card resolves automatically."
            } else {
                "{0} other cards resolve automatically."
            };
            decision.selection.hint = Some(super::message::number(key, deferred as i64));
        }
        if let Some(p) = access {
            let (from, index, total) = g.access_position(p.uid);
            out["accessing"] = json!({"id":p.id.name(),"from":from,"index":index});
            if let Some(n) = total {
                out["accessing"]["total"] = n.saturating_sub(deferred).into();
            }
        }
        if let Some(run) = &g.run {
            let mut state = RunView::default();
            self.run(&mut state, decision, run, access);
            for (key, value) in [
                ("run", state.current),
                ("runSource", state.source),
                ("priorAccess", state.prior_access),
            ] {
                if !value.is_null() {
                    out[key] = value;
                }
            }
        } else if let Some(runner::Pending::Route { source, spec }) = g.runner_pending.as_ref()
            && g.has_run_target(spec.target)
            && let Some(p) = g.route_focus(*source)
            && g.public_piece(p.uid).is_some()
        {
            out["runSource"] = json!({"id":p.id.name(),"uid":g.handle(p)});
        }
    }

    fn local_controls(&self, menu: &[Action], out: &mut Value) {
        let (g, seat) = (self.g, self.seat);
        let turns = g.kept_turns(seat);
        if !turns.is_empty() {
            out["turnPasses"] = json!(turns);
        }
        if seat != g.side {
            return;
        }
        let mut offers = action_offers(g, menu);
        let mode = if g.manual_windows[seat as usize] {
            Mode::Always
        } else {
            Mode::Smart
        };
        if let Some(reason) = priority::pause(g, menu, Opening::Policy(mode)) {
            out["pause"] = pause(reason, &mut offers);
        }
        expose_groups(out, g, seat, menu);
        out["actions"] = Value::Array(offers);
    }
}
