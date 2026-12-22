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

pub(super) fn subroutine(id: PrintId, index: usize, sub: Subroutine) -> Value {
    let label = if definition(id).is_some_and(|d| d.modifiers.contains(&Modifier::EndRunPerPower)) {
        if matches!(sub, Subroutine::EndRun) {
            "End the run."
        } else {
            "Trash this ice."
        }
    } else {
        card(id)
            .text
            .lines()
            .filter_map(|s| s.strip_prefix("[subroutine] "))
            .nth(index)
            .unwrap_or(if matches!(sub, Subroutine::EndRun) {
                "End the run."
            } else {
                "Subroutine"
            })
    };
    let mut result = json!({"label":label,"labelMessage":{"key":label}});
    use Subroutine::*;
    result["subEffect"] = match sub {
        EndRun => json!({"end":"run"}),
        TrashThisIce => json!({"selfTrash":true}),
        GainAndEndRun(_) => json!({"credit":true,"end":"run"}),
        NetDamage(n) | NetDamageThenJackOut(n) => json!({"damage":n}),
        NetDamageEndIfOdd(n) => json!({"damage":n,"end":"conditional","endOnOddCost":true}),
        InstallIceInward => json!({"installFrom":"hqArchives","iceOnly":"inward"}),
        Gain(_) => json!({"credit":true}),
        LoseCredits(n) => json!({"credit":true,"creditLoss":n}),
        EndIfCreditsAtMost(_) | EndAtThreat(_) => json!({"end":"conditional"}),
        CoreDamage(n) => json!({"core":true,"damage":n}),
        NetDamageIfTagged { amount, .. } => json!({"damage":amount}),
        EndUnlessNetDamage(n) => json!({"end":"unless","damage":n}),
        OptionalAdvance => return result,
        Tag(_) | TagUnlessPay { .. } => json!({"tag":true}),
        TrashProgramOrEndRun => json!({"trash":true, "end":"run"}),
        TrashInstalledRunner | TrashProgram => json!({"trash":true}),
        TrashInstalledRunnerAndGain(_) => json!({"trash":true,"credit":true}),
        OptionalInstallFromHq => json!({"installFrom":"hq"}),
        OptionalInstallFromHqOrArchives => json!({"installFrom":"hqArchives"}),
        PreventStealTrash => json!({"noSteal":true}),
    };
    result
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
        for (name, n) in [
            ("advancement", p.advancement),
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
        if matches!(zone, Zone::Scored | Zone::CorpScored) && p.agenda > 0 {
            f["scoreEffect"] = (zone == Zone::CorpScored).into();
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
        if zone == Zone::Identity && g.serial > 0 {
            use trace7_cards::{Event, effects};
            let mut limits = Vec::new();
            for (event, label, used) in [
                (Event::FirstTag, "Tag bonus", g.received_tag),
                (
                    Event::FirstAccessTrash,
                    "Access trash bonus",
                    p.used == Some(g.serial),
                ),
                (
                    Event::CentralAccessEnded,
                    "Access credits",
                    p.used == Some(g.serial),
                ),
                (
                    Event::FirstCore,
                    "Draw and sabotage",
                    g.runner_state.first_core == Some(g.serial),
                ),
                (Event::FirstRdRun, "Charge", g.ran.iter().any(|s| s == "rd")),
            ] {
                if effects(p.id, event).next().is_some() {
                    limits.push(json!({"label":label,"used":used}));
                }
            }
            if !limits.is_empty() {
                f["turnLimits"] = limits.into();
            }
        }
        if zone == Zone::Identity
            && g.serial > 0
            && definition(p.id).is_some_and(|d| {
                d.modifiers
                    .iter()
                    .any(|m| matches!(m, Modifier::ExtraWithoutBreaking(_)))
            })
        {
            f["turnLimits"] = json!([{"label":"Extra access","used":p.used==Some(g.serial)}]);
        }
        if !installed {
            return f;
        }
        if p.faceup
            && let Some(d) = definition(p.id)
        {
            let mut limits = Vec::new();
            if d.abilities.iter().any(|a| a.once) {
                let label = if d
                    .modifiers
                    .iter()
                    .any(|m| matches!(m, Modifier::RedirectArchivesWithStealth(_)))
                {
                    "Archives run"
                } else if d
                    .modifiers
                    .iter()
                    .any(|m| matches!(m, Modifier::ReplaceRevealTrash(_)))
                {
                    "R&D run"
                } else if d
                    .abilities
                    .iter()
                    .any(|a| a.once && matches!(a.effects, [Effect::WeakenIce(_)]))
                {
                    "Strength reduction"
                } else {
                    "Payout"
                };
                limits.push(json!({"label":label,"used":p.used==Some(g.serial)}));
            }
            for t in d.triggers {
                use trace7_cards::{Event, Response, RunnerEffect};
                let (label, used) = match (t.on, t.effect()) {
                    (
                        Event::FirstSuccessfulRun,
                        Effect::Runner(RunnerEffect::Response(Response::DigitalOrLink { .. })),
                    ) => ("Successful run bonus", !g.successful.is_empty()),
                    (
                        Event::FirstSuccessfulRun,
                        Effect::Runner(RunnerEffect::Response(Response::PowerSabotage(_))),
                    ) => ("Sabotage", !g.successful.is_empty()),
                    (Event::FirstFullBreak, _) => ("Grip exchange", p.used == Some(g.serial)),
                    (Event::FirstGripOrStackTrash, _) => (
                        "Return to stack bottom",
                        g.runner_state
                            .first_trash
                            .as_ref()
                            .is_some_and(|(turn, _)| *turn == g.serial),
                    ),
                    _ => continue,
                };
                limits.push(json!({"label":label,"used":used}));
            }
            for m in d.modifiers {
                let (label, used) = match m {
                    Modifier::FilterFirstDraw => {
                        ("Draw selection", g.runner_state.draw_turn == Some(g.serial))
                    }
                    Modifier::FirstDraw(_) if c.side == g.active => {
                        ("Extra card", g.runner_state.drew == Some(g.serial))
                    }
                    Modifier::FirstBreachHq(_) => {
                        ("Extra HQ access", g.breached.iter().any(|s| s == "hq"))
                    }
                    Modifier::AccessTrashWithGrip(_) => {
                        ("Trash on access", p.used == Some(g.serial))
                    }
                    Modifier::FirstProgramDiscount(_) => (
                        "Program discount",
                        g.runner_state.installed_program == Some(g.serial),
                    ),
                    _ => continue,
                };
                limits.push(json!({"label":label,"used":used}));
            }
            if !limits.is_empty() {
                f["turnLimits"] = Value::Array(limits);
            }
        }
        if own && g.serial > 0 && p.installed == g.serial {
            f["installedThisTurn"] = true.into();
        }
        if c.strength.is_some()
            && let Some(n) = run::strength(g, p.uid).or(c.strength)
        {
            f["strength"] = n.into();
        }
        if g.runner.core > 0
            && definition(p.id).is_some_and(|d| d.modifiers.contains(&Modifier::CoreStrength))
        {
            f["strengthSources"] = json!([{"label":printed(p.id).fields,"amount":g.runner.core}]);
        }
        let Some(ice) = definition(p.id).and_then(|d| d.ice) else {
            return f;
        };
        if ice.remote_strength != 0
            && g.servers
                .iter()
                .any(|s| s.id.starts_with("remote") && s.ice.iter().any(|q| q.uid == p.uid))
        {
            f["strengthSources"] =
                json!([{"label":printed(p.id).fields,"amount":ice.remote_strength}]);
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
                    let mut row = subroutine(p.id, i, sub);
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
