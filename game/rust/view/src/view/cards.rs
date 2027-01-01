use super::*;
pub mod stats;
use trace7_cards::Subroutine;

use crate::visibility::{Board as Visible, OffBoard, Zone, replacement};

pub(crate) struct Board<'a> {
    pub g: &'a Game,
    pub seat: Side,
}

pub(super) fn subroutine(id: PrintId, row: trace7_cards::ice::Row) -> Value {
    use trace7_cards::ice::RowLabel;
    let mut result = match row.label {
        RowLabel::Borrowed(template) => {
            return subroutine(
                template.print(),
                template.lookup().expect("Resolved row template"),
            );
        }
        RowLabel::Granted(text) | RowLabel::GrantedBy(_, text) | RowLabel::NamedGrant(text) => {
            let label = Message::from_text(text, Some(id));
            json!({"labelMessage": label.fields, "granted": true})
        }
        RowLabel::Printed(index) | RowLabel::Copied(index) => {
            let label = card(id)
                .text
                .lines()
                .filter_map(|s| s.strip_prefix("[subroutine]").map(str::trim_start))
                .nth(index)
                .unwrap_or("Subroutine");
            json!({"labelMessage":{"key":label}})
        }
    };
    if matches!(row.label, RowLabel::Copied(_)) {
        result["granted"] = true.into();
    }
    if let Some(effect) = crate::observation::row::consequence(id, row) {
        result["subEffect"] = json!(effect);
        if let Some(key) = effect.extra_condition {
            result["subEffect"][key] = true.into();
        }
    }
    result
}

pub(super) fn displayed_sub(g: &Game, ice: &Piece, i: usize, row: trace7_cards::ice::Row) -> Value {
    projected_sub(g, ice, Some(i), row)
}

fn projected_sub(g: &Game, ice: &Piece, slot: Option<usize>, row: trace7_cards::ice::Row) -> Value {
    let no_end = g
        .run
        .as_ref()
        .is_some_and(|r| r.ice == Some(ice.uid) && r.row_end_prevented(slot));
    resolved_sub(
        ice.id,
        row,
        slot.and_then(|i| replacement(g, ice, i)),
        no_end,
    )
}

pub(super) fn resolved_sub(
    id: PrintId,
    row: trace7_cards::ice::Row,
    replacement: Option<&'static trace7_cards::ice::Assignment>,
    no_end: bool,
) -> Value {
    let Some(rule) = replacement else {
        let mut shown = subroutine(id, row);
        if no_end
            && let Some(end) = shown["subEffect"]
                .as_object_mut()
                .and_then(|m| m.remove("end"))
        {
            let prevented = msg("Can’t end the run this encounter.");
            let label =
                if end == "run" && shown["subEffect"].as_object().is_some_and(|m| m.is_empty()) {
                    prevented
                } else {
                    Message {
                        fields: shown["labelMessage"].take(),
                    }
                    .join(" · ", prevented)
                };
            if matches!(row.instruction, Subroutine::EndRun) {
                shown["subEffect"]["safeToFire"] = true.into();
            }
            shown["labelMessage"] = label.fields;
        }
        return shown;
    };
    let label = nested(rule.label, super::message::title(rule.alias));
    json!({"labelMessage":label.fields,"subEffect":{"damage":rule.net,"replacement":rule.replacement}})
}

pub(super) fn turn_limits(g: &Game, p: &Piece, viewer: Side) -> Option<Value> {
    let limits = crate::observation::turn_limits(g, p, viewer)?;
    Some(Value::Array(
        limits
            .into_iter()
            .map(|(label, used)| json!({"label":label,"used":used}))
            .collect(),
    ))
}

/// Shared by the face and its stat receipts. A turn declaration names the
/// original public source even after it leaves play or another run starts.
fn suppression(g: &Game, p: &Piece) -> Option<(crate::Source, &'static str)> {
    let card = p.id.card();
    if card.kind == Kind::Identity {
        return Some((g.identity_suppressor(card.side)?.into(), "event"));
    }
    if let Some((source, through)) = g.temporary_suppression(p.uid) {
        let until = if through == g.serial {
            "corpTurn"
        } else {
            "nextCorpTurn"
        };
        return Some((source, until));
    }
    if g.run_suppresses(p.uid) {
        return Some((g.piece(g.run.as_ref()?.source?)?.into(), "run"));
    }
    None
}

impl<'a> Board<'a> {
    pub(super) fn visibility(&self) -> Visible<'a> {
        Visible {
            g: self.g,
            seat: self.seat,
        }
    }
    fn other_face(&self, p: &Piece, disposition: OffBoard) -> Value {
        let mut face = self.face(p, disposition.zone());
        face["otherZone"] = match disposition {
            OffBoard::Removed => "removed",
            OffBoard::Resolving => "resolving",
            OffBoard::Aside | OffBoard::PrivateAside => "aside",
        }
        .into();
        face
    }

    /// The decision shows the same physical card and visible attachments
    /// as its board slot. Scoring badges belong only in the score area.
    pub(super) fn focus(&self, p: &Piece) -> Value {
        match self.visibility().focus_zone(p) {
            (_, Some(disposition)) => self.other_face(p, disposition),
            (zone, None) => self.render_face(p, zone, None),
        }
    }

    pub fn face(&self, p: &Piece, zone: Zone) -> Value {
        let scored = match zone {
            Zone::CorpScored => Some(Side::Corp),
            Zone::Scored => Some(Side::Runner),
            _ => None,
        };
        self.render_face(p, zone, scored)
    }

    fn render_face(&self, p: &Piece, zone: Zone, scored: Option<Side>) -> Value {
        let g = self.g;
        let c = card(p.id);
        let own = c.side == self.seat;
        let installed = zone == Zone::Installed;
        let visible = self.visibility().visible(p, zone);
        let mut has_point_modifier = false;
        let mut f = json!({"uid":g.handle(p)});
        // The public run source is visible on *every* affected card.
        // Set the marker before returning an opaque facedown card.
        let suppressed = installed && g.suppressed(p.uid);
        if (zone == Zone::Identity || suppressed)
            && let Some((source, until)) = suppression(g, p)
        {
            f["suppressed"] = json!({"source":source.print,"until":until});
        }
        for (name, kind) in [
            ("advancement", crate::CounterKind::Advancement),
            ("agenda", crate::CounterKind::Agenda),
            (
                if p.hosts_bad_publicity() {
                    "hostedBadPub"
                } else {
                    "badPub"
                },
                crate::CounterKind::BadPublicity,
            ),
            ("credit", crate::CounterKind::Credits),
            ("power", crate::CounterKind::Power),
            ("virus", crate::CounterKind::Virus),
        ] {
            if let Some(amount) = p.counter(kind) {
                f["counters"][name] = amount.into();
            }
        }
        if installed && p.host.is_some() {
            f["hostedState"] = "installed".into();
            if visible
                && definition(p.id)
                    .is_some_and(|d| d.modifiers.contains(&trace7_cards::Modifier::SuppressHost))
            {
                f["suppressesHost"] = true.into();
            }
        }
        if installed || matches!(zone, Zone::Identity | Zone::Scored | Zone::CorpScored) {
            let mut hosted = if installed {
                self.visibility()
                    .installed_children(p)
                    .map(|q| self.face(q, Zone::Installed))
                    .collect()
            } else {
                Vec::new()
            };
            if installed {
                hosted.extend(
                    self.visibility()
                        .installing_on(p)
                        .map(|q| self.face(q, Zone::Revealed)),
                );
            }
            hosted.extend(self.visibility().held_children(p).map(|q| {
                // A facedown hosted card has the same visibility grant as
                // a card in its owner's hand, even if the host is public.
                let mut held = self.face(q, Zone::Hand);
                if !q.faceup && self.visibility().visible(q, Zone::Hand) {
                    held["facedown"] = true.into();
                }
                held["hostedState"] = "held".into();
                if let Some(condition) = self.visibility().held_condition(q, zone) {
                    held["hostedCondition"] = true.into();
                    if scored.is_some()
                        && let Some(delta) = condition.points_modifier
                    {
                        held["pointsModifier"] = delta.into();
                        has_point_modifier |= delta != 0;
                    }
                }
                held
            }));
            if !hosted.is_empty() {
                f["hosted"] = Value::Array(hosted);
            }
        }
        if !visible {
            if let Some(print) = self.visibility().remembered_print(p, zone) {
                f["seenId"] = print.name().into();
            }
            if p.host.is_some() {
                f["hostedSide"] = c.side.name().into();
            }
            return f;
        }
        f["id"] = p.id.name().into();
        if let Some(source) = self.visibility().credit_source(p, zone) {
            if source.recurring {
                f["recurringCredit"] = true.into();
            }
            if source.stealth {
                f["stealthCredit"] = true.into();
            }
        }
        if p.rezzed {
            f["rezzed"] = true.into();
        } else if !p.faceup && (installed || c.side == Side::Corp && zone == Zone::Discard) {
            f["facedown"] = true.into();
        }
        if p.face > 0 {
            f["face"] = p.face.into();
            if let Some(face) = c.faces.get(usize::from(p.face - 1)) {
                f["title"] = face.title.as_str().into();
            }
        }
        if c.kind == Kind::Agenda {
            let threshold = g.requirement(p);
            f["advancement"] = threshold.into();
            if own
                && installed
                && p.advancement >= threshold
                && definition(p.id).is_some_and(|d| {
                    d.scoring.is_some_and(|s| s.overadvance.is_some())
                        || d.triggers
                            .iter()
                            .any(|trigger| trigger.on == crate::Event::Advanced)
                        || d.modifiers
                            .iter()
                            .any(|m| matches!(m, Modifier::AgendaPerExcess { .. }))
                })
            {
                f["overadvanceBenefit"] = true.into();
            }
        }
        if let Some(side) = scored {
            if let Some(points) = self.visibility().score_points(p, zone)
                && (points != c.points.unwrap_or_default() || has_point_modifier)
            {
                f["points"] = points.into();
            }
            let active = match definition(p.id).and_then(|d| d.scoring) {
                Some(s) if s.pending_this_turn => {
                    side == Side::Corp && p.scored_turn == Some(g.serial)
                }
                Some(s) if s.score_effect.is_some() => s.score_effect == Some(side),
                _ if side == Side::Corp
                    && g.delayed_derezzes().any(|d| {
                        d.source.uid == p.uid
                            && matches!(d.target, crate::corp::temporary::DerezTarget::Ice { .. })
                    }) =>
                {
                    true
                }
                _ => p.agenda > 0 && p.score_active(side),
            };
            if active || p.agenda > 0 {
                f["scoreEffect"] = active.into();
            }
        }
        if installed
            && p.faceup
            && let Some(r) = g.active_run()
            && let Some(label) = definition(p.id).and_then(|d| d.run_notes.first_encounter)
        {
            f["runLimits"] = json!([{"label":label, "used":r.run_effects().encounters > 0}]);
        }
        if let Some(r) = g.run.as_ref().filter(|r| r.source == Some(p.uid))
            && let Some(d) = definition(p.id)
            && let Some(label) = d.run_notes.first_stop_price
        {
            f["runLimits"] = json!([{"label":label,"used":r.run_effects().stopped_once}]);
        }
        if let Some(r) = g.run.as_ref().filter(|r| r.source == Some(p.uid))
            && let Some(d) = definition(p.id)
            && !d.run_notes.bypasses.is_empty()
        {
            f["runLimits"]=d.run_notes.bypasses.iter().enumerate()
                .filter(|(_,limit)|g.threat()>=limit.threat)
                .map(|(index,limit)|json!({"label":limit.label,"used":usize::from(r.run_effects().encounters)>index})).collect();
        }
        if installed && p.faceup && !g.runner_state.server_uses.is_empty() {
            let blocked: Vec<_> = g.blocked_servers(p.uid).collect();
            if !blocked.is_empty() {
                f["blockedServers"] = blocked.into();
            }
        }
        // Visibility alone does not activate text on an unrezzed card.
        let active = zone == Zone::CorpScored
            || (zone == Zone::Identity && !g.suppressed(p.uid))
            || (installed && !suppressed && (p.faceup || p.rezzed))
            // An access also projects the installed copy as a revealed
            // focus. Keep its limits there only while its text is active.
            || (zone == Zone::Revealed
                && p.rezzed
                && g.installed().any(|card| card.uid == p.uid)
                && !g.suppressed(p.uid));
        if g.serial > 0
            && active
            && let Some(limits) = turn_limits(g, p, self.seat)
        {
            f["turnLimits"] = limits;
        }
        if active
            && let Some(r) = g.active_run()
            && let Some(d) = definition(p.id)
        {
            if let Some(label) = d.run_notes.first_approach
                && g.server(&r.server)
                    .is_some_and(|s| s.root.iter().any(|q| q.uid == p.uid))
            {
                f["runLimits"] =
                    json!([{"label":label, "used":r.approached_servers.contains(&r.server)}]);
            }
            for a in d.abilities {
                if let Some(trace7_cards::ability::Requirement::OncePerRunAtThreat {
                    minimum,
                    label,
                }) = a.requirement
                    && g.threat() >= minimum
                {
                    f["runLimits"] = json!([{"label":label, "used":r.used_this_run(p.uid)}]);
                }
            }
        }
        if !installed {
            return f;
        }
        if own && g.serial > 0 && p.installed == g.serial {
            f["installedThisTurn"] = true.into();
        }
        {
            use run::StrengthSource::*;
            let mut sources = Vec::new();
            let collect = |source: run::StrengthSource<'_>, amount| {
                let label = match source {
                    Printed => printed(p.id),
                    Card(id) => printed(id),
                    Contributor(piece, _) => printed(piece.id),
                    Server(key, site) => nested(key, server(site)),
                    Finale(label) => msg("Finale").join(" · ", msg(label)),
                    Turn => msg("This turn"),
                    Run => msg("This run"),
                    Encounter => msg("This encounter"),
                };
                let mut row = json!({"label":label.fields,"amount":amount});
                if matches!(source, Run) {
                    row["until"] = "run".into();
                }
                sources.push(row);
            };
            if let Some(total) = self.visibility().strength(p, zone, collect, None) {
                f["strength"] = total.into();
                if !sources.is_empty() {
                    f["strengthSources"] = Value::Array(sources);
                }
            }
        }
        if definition(p.id).and_then(|d| d.ice).is_none() {
            return f;
        }
        let live = g
            .run
            .as_ref()
            .map(|r| r.displayed_encounter())
            .filter(|r| r.ice == Some(p.uid));
        if let Some(types) = stats::IceTypes::displayed(g, p) {
            f["iceTypes"] = types.labels();
        }
        f["subs"] = Value::Array(
            run::displayed_subroutines(g, p)
                .map(|(slot, sub)| {
                    let status = live.and_then(|r| r.subs.get(slot?));
                    let mut row = projected_sub(g, p, slot, sub);
                    if let Some(id) = live.and_then(|r| r.row_id(slot?)) {
                        row["rowId"] = g.row_handle(id).into();
                    }
                    row["broken"] = status.is_some_and(|s| s.broken).into();
                    row["fired"] = status.is_some_and(|s| s.fired).into();
                    row
                })
                .collect(),
        );
        f
    }

    pub fn pile(&self, cards: &[Piece], zone: Zone) -> Value {
        Value::Array(cards.iter().map(|p| self.face(p, zone)).collect())
    }

    pub fn player(&self, owner: Side) -> Value {
        let g = self.g;
        let p = g.player(owner);
        let mut out = json!({
            "deck":self.visibility().deck_count(owner),"other":[],"credits":p.credits,"clicks":self.visibility().clicks(owner),
            "goal":g.goal_for(owner),"points":p.points,"handSize":if owner==Side::Runner {
                i64::from(runner::grip_limit(g))
            } else {
                limit(g,owner) as i64
            }
        });
        out["identity"] = self.face(&p.identity, Zone::Identity);
        if self.seat == owner
            && let Some(d) = definition(p.identity.id)
            && let Some(caption) = d.identity_caption
            && let Some(ability) = d.abilities.first()
            && !matches!(ability.requirement, Some(trace7_cards::ability::Requirement::Face(face)) if p.identity.face != face)
        {
            let cost = ability.cost.clicks().unwrap_or(0);
            let mut profile = json!({"caption":caption,"clickCost":cost});
            if let trace7_cards::Cost::ClickAndPay(credits) = ability.cost {
                profile["creditCost"] = credits.into();
            }
            if ability.once && p.identity.used == Some(g.serial) {
                profile["used"] = true.into();
            }
            out["identityAbility"] = profile;
        }
        out["other"] = Value::Array(
            self.visibility()
                .off_board(owner)
                .map(|(piece, disposition)| self.other_face(piece, disposition))
                .chain(
                    self.visibility()
                        .installing(owner)
                        .map(|p| self.face(p, Zone::Revealed)),
                )
                .collect(),
        );
        let zone = if self.seat == owner {
            Zone::Hand
        } else {
            Zone::Revealed
        };
        out["hand"] = Value::Array(
            self.visibility()
                .hand(owner)
                .enumerate()
                .map(|(i, p)| match p {
                    Some(p) => self.face(p, zone),
                    None => json!({"uid":format!("hidden-{i}")}),
                })
                .collect(),
        );
        out["discard"] = Value::Array(
            self.visibility()
                .discard(owner)
                .map(|card| self.face(card, Zone::Discard))
                .collect(),
        );
        out["scored"] = self.pile(
            &p.scored,
            if owner == Side::Corp {
                Zone::CorpScored
            } else {
                Zone::Scored
            },
        );
        if owner == Side::Corp {
            let sources: Vec<_> = g
                .corp_hand_sources()
                .map(|(p, amount)| json!({"id":p.id.name(),"uid":g.handle(p),"amount":amount}))
                .collect();
            if !sources.is_empty() {
                out["handSizeSources"] = Value::Array(sources);
            }
            out["badPub"] = g.bad_pub.into();
            out["playedDouble"] =
                (g.active == Side::Corp && g.this_turn.played_double == Some(g.serial)).into();
        } else {
            if self.seat == owner
                && g.active == owner
                && g.runner_state.this_turn.played_run == Some(g.serial)
            {
                out["playedRunEvent"] = true.into();
            }
            if g.trashable_access_visible_to(self.seat) {
                out["trashableAccess"] = true.into();
            }
            out["tags"] = p.tags.into();
            let price = g.remove_tag_price();
            if price != 2 {
                out["tagPrice"] = price.into();
            }
            let mut memory = Vec::new();
            let (used, limit) =
                runner::memory::visible_with_sources(&self.visibility(), |p, amount| {
                    memory.push(json!({"uid":g.handle(p),"amount":amount}));
                });
            out["memory"] = used.into();
            out["maxMemory"] = limit.into();
            let hand: Vec<_> = g
                .runner_hand_sources()
                .map(|(p, amount)| json!({"id":p.id.name(),"uid":g.handle(p),"amount":amount}))
                .collect();
            if !hand.is_empty() {
                out["handSizeSources"] = Value::Array(hand);
            }
            if !memory.is_empty() {
                out["memorySources"] = Value::Array(memory);
            }
        }
        out
    }
}
