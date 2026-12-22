use super::*;
use trace7_cards::Subroutine;

/// Face-up, installed and known rezzed are different visibility grants.
/// In particular, the non-owner cannot identify a card via a strength field.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Zone {
    Hand,
    Installed,
    Identity,
    Discard,
    Scored,
    CorpScored,
    Revealed,
}

pub(super) struct Board<'a> {
    pub g: &'a Game,
    pub seat: Side,
}

pub(super) fn subroutine(id: PrintId, row: trace7_cards::ice::Row) -> Value {
    use trace7_cards::ice::RowLabel;
    let sub = row.instruction;
    let label = match row.label {
        RowLabel::Granted(label) => label,
        RowLabel::Printed(index) => card(id)
            .text
            .lines()
            .filter_map(|s| s.strip_prefix("[subroutine]").map(str::trim_start))
            .nth(index)
            .unwrap_or("Subroutine"),
    };
    let mut result = json!({"label":label,"labelMessage":{"key":label}});
    use Subroutine::*;
    use trace7_cards::ice::{AfterDamage, InstallFrom};
    result["subEffect"] = match sub {
        EndRun => json!({"end":"run"}),
        TrashThisIce => json!({"selfTrash":true}),
        Resolve { credit, end, .. } => {
            let mut risk = json!({});
            if credit {
                risk["credit"] = true.into();
            }
            if end {
                risk["end"] = "run".into();
            }
            risk
        }
        Damage(hit) => {
            let mut risk = json!({"damage":hit.amount});
            if hit.kind == trace7_cards::behavior::Damage::Core {
                risk["core"] = true.into();
            }
            if let AfterDamage::EndIf { risk: key, .. } = hit.after {
                risk["end"] = "conditional".into();
                risk[key] = true.into();
            }
            risk
        }
        InstallIceInward => json!({"installFrom":"hqArchives","iceOnly":"inward"}),
        Gain(_) => json!({"credit":true}),
        LoseCredits(n) => json!({"credit":true,"creditLoss":n}),
        EndIf(_) => json!({"end":"conditional"}),
        EndUnlessNetDamage(n) => json!({"end":"unless","damage":n}),
        OptionalAdvance | LoseClicks(_) => return result,
        Tag(_) | TagUnlessPay { .. } => json!({"tag":true}),
        Trash(rule) => {
            let mut risk = json!({"trash":true});
            if rule.or_end_run {
                risk["end"] = "run".into();
            }
            if rule.gain > 0 {
                risk["credit"] = true.into();
            }
            risk
        }
        OptionalInstall(InstallFrom::Hq) => json!({"installFrom":"hq"}),
        OptionalInstall(InstallFrom::HqOrArchives) => json!({"installFrom":"hqArchives"}),
        PreventStealTrash => json!({"noSteal":true}),
    };
    result
}

fn turn_limits(g: &Game, p: &Piece) -> Option<Value> {
    use trace7_cards::limits::Usage;
    let mut rows = Vec::new();
    for limit in definition(p.id)?.turn_limits {
        if limit.owner_turn_only && p.id.card().side != g.active {
            continue;
        }
        let used = match limit.usage {
            Usage::Source => p.used == Some(g.serial),
            Usage::Tag => g.received_tag,
            Usage::CoreDamage => g.runner_state.first_core == Some(g.serial),
            Usage::StealOrTrash => g.stolen_this_turn || g.trashed_corp_this_turn,
            Usage::SuccessfulRun => !g.successful.is_empty(),
            Usage::Run(server) => g.ran.iter().any(|s| s == server),
            Usage::Breach(server) => g.breached.iter().any(|s| s == server),
            Usage::ProgramInstall => g.runner_state.installed_program == Some(g.serial),
            Usage::GripOrStackTrash => g
                .runner_state
                .first_trash
                .as_ref()
                .is_some_and(|(turn, _)| *turn == g.serial),
            Usage::RunnerDraw => g.runner_state.draw_turn == Some(g.serial),
            Usage::BasicDraw => g.runner_state.drew == Some(g.serial),
        };
        rows.push(json!({"label":limit.label,"used":used}));
    }
    (!rows.is_empty()).then_some(Value::Array(rows))
}

impl Board<'_> {
    pub fn face(&self, p: &Piece, zone: Zone) -> Value {
        let g = self.g;
        let c = card(p.id);
        let own = c.side == self.seat;
        let installed = zone == Zone::Installed;
        let visible = own
            || p.faceup
            || p.rezzed
            || matches!(
                zone,
                Zone::Identity | Zone::Scored | Zone::CorpScored | Zone::Revealed
            );
        let mut f = json!({"uid":g.handle(p)});
        // The public run source is visible on *every* affected card.
        // Set the marker before returning an opaque facedown card.
        let suppressed = installed && g.suppressed(p.uid);
        if suppressed
            && let Some(source) = g
                .run
                .as_ref()
                .and_then(|r| r.source)
                .and_then(|uid| g.piece(uid))
        {
            f["suppressed"] = json!({"source":source.id,"until":"run"});
        }
        if p.advancement != 0 || p.advancement_spent {
            f["counters"]["advancement"] = p.advancement.into();
        }
        for (name, n) in [
            ("agenda", p.agenda),
            ("credit", p.credits),
            ("power", p.power),
            ("virus", p.virus),
        ] {
            if n != 0 {
                f["counters"][name] = n.into();
            }
        }
        if installed && p.host.is_some() {
            f["hostedState"] = "installed".into();
        }
        if installed && p.host.is_none() {
            let hosted = g
                .rig
                .iter()
                .filter(|q| q.host == Some(p.uid))
                .map(|q| self.face(q, Zone::Installed))
                .collect::<Vec<_>>();
            if !hosted.is_empty() {
                f["hosted"] = Value::Array(hosted);
            }
        }
        if !visible {
            if installed && c.side == Side::Corp && self.seat == Side::Runner && p.runner_seen {
                f["seenId"] = p.id.name().into();
            }
            if p.host.is_some() {
                f["hostedSide"] = c.side.name().into();
            }
            return f;
        }
        f["id"] = p.id.name().into();
        if p.rezzed {
            f["rezzed"] = true.into();
        } else if !p.faceup && (installed || c.side == Side::Corp && zone == Zone::Discard) {
            f["facedown"] = true.into();
        }
        if c.kind == Kind::Agenda {
            let threshold = g.requirement(p);
            f["advancement"] = threshold.into();
            if own
                && installed
                && p.advancement >= threshold
                && definition(p.id).is_some_and(|d| {
                    d.modifiers
                        .iter()
                        .any(|m| matches!(m, Modifier::AgendaPerExcess(_)))
                })
            {
                f["overadvanceBenefit"] = true.into();
            }
        }
        if matches!(zone, Zone::Scored | Zone::CorpScored) {
            let side = if zone == Zone::CorpScored {
                Side::Corp
            } else {
                Side::Runner
            };
            let active = p.score_active(side);
            if active || p.agenda > 0 {
                f["scoreEffect"] = active.into();
            }
        }
        if zone == Zone::CorpScored
            && definition(p.id).is_some_and(|d| {
                d.modifiers
                    .iter()
                    .any(|m| matches!(m, Modifier::MaxHand(_)))
            })
        {
            f["scoreEffect"] = true.into();
        }
        // Visibility alone does not activate text on an unrezzed card.
        let active = matches!(zone, Zone::Identity | Zone::CorpScored)
            || (installed && !suppressed && (p.faceup || p.rezzed));
        if g.serial > 0
            && active
            && let Some(limits) = turn_limits(g, p)
        {
            f["turnLimits"] = limits;
        }
        if !installed {
            return f;
        }
        if own && g.serial > 0 && p.installed == g.serial {
            f["installedThisTurn"] = true.into();
        }
        if c.strength.is_some() {
            use run::StrengthSource::*;
            let mut sources = Vec::new();
            let total = run::with_sources(g, p, |source, amount| {
                let label = match source {
                    Printed => printed(p.id),
                    Server(key, site) => nested(key, server(site)),
                    Run => msg("This run"),
                    Encounter => msg("This encounter"),
                };
                let mut row = json!({"label":label.fields,"amount":amount});
                if matches!(source, Run) {
                    row["until"] = "run".into();
                }
                sources.push(row);
            });
            f["strength"] = total.or(c.strength).into();
            if !sources.is_empty() {
                f["strengthSources"] = Value::Array(sources);
            }
        }
        if definition(p.id).and_then(|d| d.ice).is_none() {
            return f;
        }
        let live = g.run.as_ref().filter(|r| r.ice == Some(p.uid));
        if live.is_some() {
            f["iceTypes"] = Value::Array(
                ["barrier", "code gate", "sentry"]
                    .into_iter()
                    .filter(|t| c.has_subtype(t))
                    .map(Value::from)
                    .collect(),
            );
        }
        f["subs"] = Value::Array(
            run::live_subroutines(g, p)
                .enumerate()
                .map(|(i, sub)| {
                    let status = live.and_then(|r| r.subs.get(i));
                    let mut row = subroutine(p.id, sub);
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
            "deck":p.deck.len(),"other":[],"credits":p.credits,"clicks":p.clicks,
            "goal":g.goal,"points":p.points,"handSize":limit(g,owner)
        });
        out["identity"] = self.face(&p.identity, Zone::Identity);
        out["other"] = Value::Array(
            p.removed
                .iter()
                .map(|p| (p, "removed"))
                .chain(p.resolving.iter().map(|p| (p, "resolving")))
                .map(|(piece, zone)| {
                    let mut face = self.face(piece, Zone::Revealed);
                    face["otherZone"] = zone.into();
                    face
                })
                .collect(),
        );
        out["hand"] = if self.seat == owner {
            self.pile(&p.hand, Zone::Hand)
        } else {
            // Slot numbers cannot correlate a private copy across a shuffle.
            let seen = g
                .run
                .as_ref()
                .filter(|r| owner == Side::Corp && r.server == "hq" && r.phase.name() == "breach");
            Value::Array(
                p.hand
                    .iter()
                    .enumerate()
                    .map(|(i, p)| {
                        if seen.is_some_and(|r| r.seen_hq.contains(&p.uid)) {
                            self.face(p, Zone::Revealed)
                        } else {
                            json!({"uid":format!("hidden-{i}")})
                        }
                    })
                    .collect(),
            )
        };
        out["discard"] = self.pile(&p.discard, Zone::Discard);
        out["scored"] = self.pile(
            &p.scored,
            if owner == Side::Corp {
                Zone::CorpScored
            } else {
                Zone::Scored
            },
        );
        if owner == Side::Corp {
            let mut sources = Vec::new();
            for card in std::iter::once(&p.identity).chain(&p.scored) {
                for modifier in definition(card.id).into_iter().flat_map(|d| d.modifiers) {
                    if let Modifier::MaxHand(amount) = modifier {
                        sources.push(
                            json!({"id":card.id.name(),"uid":g.handle(card),"amount":amount}),
                        );
                    }
                }
            }
            if !sources.is_empty() {
                out["handSizeSources"] = Value::Array(sources);
            }
            out["badPub"] = g.bad_pub.into();
            out["playedDouble"] =
                (g.active == Side::Corp && g.played_double == Some(g.serial)).into();
        } else {
            if self.seat == owner
                && g.active == owner
                && g.runner_state.played_run == Some(g.serial)
            {
                out["playedRunEvent"] = true.into();
            }
            out["tags"] = p.tags.into();
            out["memory"] = runner::memory(g).into();
            out["maxMemory"] = runner::max_memory(g).into();
            let mut hand = Vec::new();
            let mut memory = Vec::new();
            for p in &g.rig {
                for modifier in definition(p.id).into_iter().flat_map(|d| d.modifiers) {
                    match modifier {
                        Modifier::MaxHand(n) => {
                            hand.push(json!({"id":p.id.name(),"uid":g.handle(p),"amount":n}))
                        }
                        Modifier::Memory(n) => memory.push(json!({"uid":g.handle(p),"amount":n})),
                        _ => (),
                    }
                }
            }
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
