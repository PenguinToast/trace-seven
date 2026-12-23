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
    let mut result = match row.label {
        RowLabel::Granted(text) => {
            let label = Message::from_text(text, Some(id));
            json!({"label": label.text, "labelMessage": label.fields, "granted": true})
        }
        RowLabel::Printed(index) | RowLabel::Copied(index) => {
            let label = card(id)
                .text
                .lines()
                .filter_map(|s| s.strip_prefix("[subroutine]").map(str::trim_start))
                .nth(index)
                .unwrap_or("Subroutine");
            json!({"label":label,"labelMessage":{"key":label}})
        }
    };
    if matches!(row.label, RowLabel::Copied(_)) {
        result["granted"] = true.into();
    }
    use Subroutine::*;
    use trace7_cards::ice::{AfterDamage, InstallFrom, Penalty, Risk};
    result["subEffect"] = match sub {
        EndRun => json!({"end":"run"}),
        Copy(trace7_cards::ice::CopyScope::Class(_)) => return result,
        Copy(_) => json!({"copySub":true}),
        TrashThisIce => json!({"selfTrash":true,"safeToFire":true}),
        PayOr { penalty, .. } => match penalty {
            Penalty::EndRun => json!({"end":"unless"}),
            Penalty::Tag => json!({"tag":true}),
            Penalty::TrashProgram => json!({"trash":true}),
            Penalty::NetDamage(n) => json!({"damage":n}),
        },
        NetUnlessJackOut(n) => json!({"damage":n}),
        MandatoryPayment(n) => json!({"end":"conditional","creditLoss":n}),
        CorpPayToContinue(_) => json!({"end":"conditional"}),
        PayOrTrash(_) => json!({"credit":true,"trash":true}),
        CoreOrEnd(trace7_cards::ice::CoreOffer::Suffer) => {
            json!({"damage":1,"core":true,"end":"unless"})
        }
        CoreOrEnd(_) => json!({"damage":1,"end":"conditional"}),
        RunnerGain(n) => json!({"safeToFire":true,"runnerGain":n}),
        GrantOtherIce | GrantNextIce | CopyNextRows => return result,
        OnFire(risk) | Dynamic(risk, _) | IfSubtype(_, risk, _) => match risk {
            Risk::CreditLoss(n) => json!({"credit":true,"creditLoss":n}),
            Risk::None => return result,
            Risk::Credits => json!({"credit":true}),
            Risk::DamageAndTagsPerTag => json!({"damagePerTag":true,"tag":true}),
            Risk::Damage(n) => json!({"damage":n}),
            Risk::SelfTrash => json!({"selfTrash":true}),
            Risk::DamageAndSelfTrash(n) => json!({"damage":n, "selfTrash":true}),
            Risk::Core(n) => json!({"core":true,"damage":n}),
            Risk::DamageOrTag(n) => json!({"damage":n,"tag":true}),
            Risk::CreditsOrTag => json!({"credit":true,"tag":true}),
            Risk::EndOrTag => json!({"end":"run","tag":true}),
            Risk::Tag => json!({"tag":true}),
            Risk::Trash => json!({"trash":true}),
            Risk::ConditionalEnd => json!({"end":"conditional"}),
            Risk::ConditionalEndAndCredits => json!({"credit":true,"end":"conditional"}),
            Risk::ConditionalEndAndDamage(n) => json!({"end":"conditional","damage":n}),
            Risk::ConditionalEndAndTag => json!({"end":"conditional","tag":true}),
            Risk::EndRun => json!({"end":"run"}),
            Risk::EndUnless => json!({"end":"unless"}),
        },
        Resolve(_) | Trace(_) => {
            let (effects, end) = match sub {
                Resolve(effects) => (effects, "run"),
                Trace(trace) => (trace.success, "conditional"),
                _ => unreachable!(),
            };
            let mut risk = json!({});
            if matches!(sub, Trace(trace) if trace.margin_trash) {
                risk["trash"] = true.into();
            }
            for effect in effects {
                use trace7_cards::{CorpEffect, Effect};
                match effect {
                    Effect::Gain(_) => risk["credit"] = true.into(),
                    Effect::IceTrash(_) => risk["trash"] = true.into(),
                    Effect::LoseClicksOrEnd(_) => risk["end"] = "conditional".into(),
                    Effect::Corp(CorpEffect::Orders(trace7_cards::Orders::TrashInstalled(_))) => {
                        risk["trash"] = true.into()
                    }
                    Effect::Corp(CorpEffect::Orders(trace7_cards::Orders::InstallFrom(
                        trace7_cards::Origin::Top(n),
                    ))) => risk["installFrom"] = format!("rd{n}").into(),
                    Effect::Corp(CorpEffect::SelectCards(trace7_cards::Selection::Installed {
                        ..
                    })) if definition(id).and_then(|d| d.target()).is_some_and(|t| {
                        matches!(t.destination, trace7_cards::selection::Destination::Grip)
                    }) =>
                    {
                        risk["returnToGrip"] = true.into();
                    }
                    Effect::Corp(CorpEffect::SelectCards(trace7_cards::Selection::TrashFromHq)) => {
                        if let Some(trace7_cards::orders::Rule::TrashFromHq { effects, .. }) =
                            definition(id).and_then(|d| d.order_rule)
                            && effects.contains(&Effect::Corp(CorpEffect::EndRun))
                        {
                            risk["end"] = "conditional".into();
                        }
                    }
                    Effect::Corp(CorpEffect::EndRun) => risk["end"] = end.into(),
                    Effect::Damage(kind, n) | Effect::UnpreventableDamage(kind, n) => {
                        risk["damage"] = (*n).into();
                        if *kind == trace7_cards::behavior::Damage::Core {
                            risk["core"] = true.into();
                        }
                    }
                    Effect::Tag(_) => risk["tag"] = true.into(),
                    Effect::LimitRunAccess(0) | Effect::LockAccess => risk["noSteal"] = true.into(),
                    Effect::Psi(_)
                        if definition(id).and_then(|d| d.psi).is_some_and(|rule| {
                            rule.on_different
                                .contains(&Effect::Corp(CorpEffect::EndRun))
                        }) =>
                    {
                        risk["end"] = "conditional".into()
                    }
                    Effect::Corp(CorpEffect::SelectCards(trace7_cards::Selection::Installed {
                        ..
                    })) if definition(id).and_then(|d| d.target()).is_some_and(|t| {
                        matches!(t.destination, trace7_cards::selection::Destination::Trash)
                    }) =>
                    {
                        risk["trash"] = true.into()
                    }
                    Effect::PreventRunSpending => risk["noSpend"] = true.into(),
                    Effect::Corp(CorpEffect::LoseRunnerCredits(n)) => {
                        risk["creditLoss"] = (*n).into()
                    }
                    Effect::TrashSelf => risk["selfTrash"] = true.into(),
                    _ => (),
                }
            }
            if risk.as_object().is_some_and(|v| v.is_empty()) {
                return result;
            }
            risk
        }
        Damage(hit) => {
            let mut risk = json!({"damage":hit.amount});
            if let AfterDamage::ExtraIfChosenType(amount) = hit.after {
                risk["damage"] = (hit.amount + amount).into();
            }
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
        MillOrNet(n) => json!({"damage":n}),
        EndUnlessNetDamage(n) => json!({"end":"unless","damage":n}),
        OptionalAdvance | LoseClicks(_) | Strengthen(_) => return result,
        Tag(_) | TagUnlessPay { .. } => json!({"tag":true}),
        TrashAll(_) => json!({"trash":true}),
        Trash(rule) => {
            let mut risk = json!({"trash":true});
            use trace7_cards::ice::TrashChoice;
            match rule.alternative {
                TrashChoice::DeclineCore => {
                    risk["damage"] = 1.into();
                    risk["core"] = true.into();
                }
                TrashChoice::PayOrEnd { .. } | TrashChoice::DeclineEnds => {
                    risk["end"] = "unless".into()
                }
                TrashChoice::SelectOrEnd | TrashChoice::EndOrTrash | TrashChoice::ThenEnd => {
                    risk["end"] = "run".into()
                }
                _ => (),
            }
            if rule.gain > 0 {
                risk["credit"] = true.into();
            }
            if rule.trash_source {
                risk["selfTrash"] = true.into();
            }
            risk
        }
        Install(InstallFrom::Hq) => json!({"installFrom":"hq"}),
        Install(InstallFrom::FreeOtherIce) => json!({"installFrom":"hq","iceOnly":"outer"}),
        Install(InstallFrom::InwardFromHq) => json!({"installFrom":"hq","iceOnly":"inward"}),
        Install(InstallFrom::FreeProtectOther) => return result,
        Install(InstallFrom::FreeIceFromArchives) => {
            json!({"installFrom":"archives","iceOnly":"outer"})
        }
        Install(InstallFrom::InwardTemporaryBioroid) => {
            json!({"installFrom":"hqArchives","iceOnly":"inwardBioroid"})
        }
        Install(InstallFrom::Archives) => json!({"installFrom":"archives","installRequired":true}),
        Install(InstallFrom::FreeIceFromHq) => json!({"installFrom":"hq","iceOnly":"outer"}),
        Install(
            InstallFrom::HqOrArchives
            | InstallFrom::HqOrArchivesNamed
            | InstallFrom::FreeFromHqOrArchives,
        ) => {
            json!({"installFrom":"hqArchives"})
        }
        PreventStealTrash => json!({"noSteal":true}),
    };
    result
}

pub(super) fn displayed_sub(g: &Game, ice: &Piece, i: usize, row: trace7_cards::ice::Row) -> Value {
    let replacement = g
        .run
        .as_ref()
        .map(|r| r.displayed())
        .filter(|r| r.ice == Some(ice.uid))
        .and_then(|r| r.subs.get(i))
        .and_then(|sub| sub.replacement.or_else(|| g.assigned_sub(ice.uid)))
        .and_then(|id| definition(id)?.assignment);
    let Some(rule) = replacement else {
        let mut shown = subroutine(ice.id, row);
        if g.run
            .as_ref()
            .is_some_and(|r| r.ice == Some(ice.uid) && r.subroutine_end_prevented())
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
                        text: shown["label"].as_str().unwrap_or_default().into(),
                        fields: shown["labelMessage"].take(),
                    }
                    .join(" · ", prevented)
                };
            if matches!(row.instruction, Subroutine::EndRun) {
                shown["subEffect"]["safeToFire"] = true.into();
            }
            shown["label"] = label.text.into();
            shown["labelMessage"] = label.fields;
        }
        return shown;
    };
    let label = nested(rule.label, super::message::title(rule.alias));
    json!({"label":label.text,"labelMessage":label.fields,"subEffect":{"damage":rule.net,"replacement":rule.replacement}})
}

pub(super) fn turn_limits(g: &Game, p: &Piece) -> Option<Value> {
    use trace7_cards::limits::Usage;
    let mut rows = Vec::new();
    for limit in definition(p.id)?.turn_limits {
        if !limit.visible(p.id.card().side, g.active) {
            continue;
        }
        let used = match limit.usage {
            Usage::BrokenOuter => g.runner_state.broke_outer == Some(g.serial),
            Usage::Encounter => g.runner_state.encounter_count > 0,
            Usage::ServerAssignment => {
                let Some(assigned) = g
                    .runner_state
                    .assignments
                    .iter()
                    .find(|item| item.source == p.uid && g.server(&item.site).is_some())
                else {
                    continue;
                };
                assigned.spent
                    && !g.run.as_ref().is_some_and(|r| {
                        r.assigned.contains(&p.uid)
                            && matches!(
                                r.phase,
                                run::Window::EncounterIce | run::Window::Fire | run::Window::Bypass
                            )
                    })
            }
            Usage::System => crate::heist::systems::spent(g, p.id),
            Usage::CorpReveal => g.corp_revealed == Some(g.serial),
            Usage::FirstAgenda => g.stolen_this_turn || g.scored_this_turn,
            Usage::Companion => g.runner_state.companion == Some(g.serial),
            Usage::InstalledSource | Usage::FirstAdvancement => {
                if !g.installed().any(|q| q.uid == p.uid) {
                    continue;
                }
                match limit.usage {
                    Usage::FirstAdvancement => p.first_advanced == Some(g.serial),
                    _ => p.used == Some(g.serial),
                }
            }
            Usage::TagRemoved => g.removed_tag,
            Usage::AgendaOpCredit => g.agenda_op_credit,
            Usage::Source => p.used == Some(g.serial),
            Usage::RootInstall => g.servers.iter().any(|s| {
                g.installed_roots.contains(&s.id) && s.root.iter().any(|q| q.uid == p.uid)
            }),
            Usage::Tag => g.received_tag,
            Usage::CoreDamage => g.runner_state.first_core == Some(g.serial),
            Usage::FactionTrash => {
                if g.runner.identity.id.card().faction.starts_with("neutral") {
                    continue;
                }
                g.runner_state.first_faction_trash == Some(g.serial)
            }
            Usage::Purge => g.purged,
            Usage::StealOrTrash => g.stolen_this_turn || g.trashed_corp_this_turn,
            Usage::SuccessfulMark => g.runner_state.mark_success,
            Usage::InstalledVirus => g.runner_state.installed_virus,
            Usage::MarkRunEnded => g.runner_state.mark_run_ended,
            Usage::InstalledSpend => g.runner_state.installed_spend,
            Usage::SuccessfulRun => !g.successful.is_empty(),
            Usage::SuccessfulCentral => g
                .successful
                .servers()
                .iter()
                .any(|s| crate::run::central(s)),
            Usage::RunStarted => !g.ran.is_empty(),
            Usage::RootInstalled => !g.installed_roots.is_empty(),
            Usage::ResourceAction => g.runner_state.resource_action == Some(g.serial),
            Usage::OperationOnReverse if p.face == 0 => continue,
            Usage::OperationOnReverse => g.operation_played,
            Usage::DoubleOperation => g.played_double == Some(g.serial),
            Usage::Run(server) => g.ran.servers().iter().any(|s| s == server),
            Usage::Breach(server) => g.breached.iter().any(|s| s == server),
            Usage::ProgramInstall => g.runner_state.installed_program == Some(g.serial),
            Usage::HardwareInstall => g.runner_state.installed_hardware == Some(g.serial),
            Usage::FirstWeakBreak => g.runner_state.weak_break == Some(g.serial),
            Usage::GripOrStackTrash => g
                .runner_state
                .first_trash
                .as_ref()
                .is_some_and(|(turn, _)| *turn == g.serial),
            Usage::ClickGainedDuringRun => g.run_click_gains() > 0,
            Usage::RunnerDraw => g.runner_state.draw_turn == Some(g.serial),
            Usage::RunEventPlayed => g.runner_state.played_run == Some(g.serial),
            Usage::Success(server) => g.successful.servers().iter().any(|s| s == server),
            Usage::EventPlayed => g.runner_state.event_played,
            Usage::EventTrashed => g.runner_state.event_trashed,
            Usage::CorpCardTrashedByRunner => g.trashed_corp_this_turn,
            Usage::InstalledCorpCardTrashedByRunner => {
                g.runner_state.trashed_installed_corp == Some(g.serial)
            }
            Usage::BasicDraw => g.runner_state.drew == Some(g.serial),
        };
        rows.push(json!({"label":limit.label,"used":used}));
    }
    (!rows.is_empty()).then_some(Value::Array(rows))
}

impl Board<'_> {
    fn installed_children(&self, p: &Piece) -> Vec<Value> {
        let g = self.g;
        let mut children = Vec::new();
        if p.id.card().side == Side::Corp && p.id.card().kind != Kind::Ice {
            children.extend(
                g.servers
                    .iter()
                    .flat_map(|s| &s.root)
                    .filter(|q| q.host == Some(p.uid))
                    .map(|q| self.face(q, Zone::Installed)),
            );
        }
        children.extend(
            g.rig
                .iter()
                .filter(|q| q.host == Some(p.uid))
                .map(|q| self.face(q, Zone::Installed)),
        );
        children
    }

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
        if zone == Zone::Identity
            && let Some(source) = g.identity_suppressor(c.side)
        {
            f["suppressed"] = json!({"source":source.id,"until":"event"});
        }
        let suppressed = installed && g.suppressed(p.uid);
        if suppressed
            && !g.silenced_by_host(p.uid)
            && (visible || !g.current_suppresses(p.uid))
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
        if p.power_spent && p.power == 0 {
            f["counters"]["power"] = 0.into();
        }
        if (p.credit_spent > 0 || p.empty_credit_counter) && p.credits == 0 {
            f["counters"]["credit"] = 0.into();
        }
        for (name, n) in [
            ("agenda", p.agenda),
            ("badPub", p.publicity),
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
            if visible
                && definition(p.id)
                    .is_some_and(|d| d.modifiers.contains(&trace7_cards::Modifier::SuppressHost))
            {
                f["suppressesHost"] = true.into();
            }
        }
        if installed || matches!(zone, Zone::Identity | Zone::Scored | Zone::CorpScored) {
            let mut hosted = if installed {
                self.installed_children(p)
            } else {
                Vec::new()
            };
            hosted.extend(g.hosted.iter().filter(|q| q.host == Some(p.uid)).map(|q| {
                // A facedown hosted card has the same visibility grant as
                // a card in its owner's hand, even if the host is public.
                let mut held = self.face(q, Zone::Hand);
                held["hostedState"] = "held".into();
                held
            }));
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
        if (zone == Zone::Identity
            || installed && (p.faceup || p.rezzed)
            || self.g.current.is_some_and(|c| c.source == p.uid))
            && definition(p.id)
                .and_then(|d| d.recurring_credits())
                .is_some()
        {
            f["recurringCredit"] = true.into();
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
            let active = match definition(p.id).and_then(|d| d.scoring) {
                Some(s) if s.pending_this_turn => {
                    side == Side::Corp && p.scored_turn == Some(g.serial)
                }
                Some(s) if s.score_effect.is_some() => s.score_effect == Some(side),
                _ if side == Side::Corp && g.deferred_derezzes.iter().any(|d| matches!(d,
                    crate::corp::temporary::DelayedDerez::Ice { source, .. } if source.uid == p.uid
                )) => true,
                _ => p.agenda > 0 && p.score_active(side,g.pool_version),
            };
            if active || p.agenda > 0 {
                f["scoreEffect"] = active.into();
            }
        }
        if let Some(r) = g.run.as_ref().filter(|r| r.source == Some(p.uid))
            && let Some(d) = definition(p.id)
            && !d.run_notes.bypasses.is_empty()
        {
            f["runLimits"]=d.run_notes.bypasses.iter().enumerate()
                .filter(|(_,limit)|g.stats().threat>=limit.threat)
                .map(|(index,limit)|json!({"label":limit.label,"used":usize::from(r.encounters)>index})).collect();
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
            || (installed && !suppressed && (p.faceup || p.rezzed));
        if g.serial > 0
            && active
            && let Some(limits) = turn_limits(g, p)
        {
            f["turnLimits"] = limits;
        }
        if active
            && let Some(r) = g
                .run
                .as_ref()
                .filter(|r| !r.single_access && r.phase != run::Window::RunEnd)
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
                    && g.stats().threat >= minimum
                {
                    f["runLimits"] = json!([{"label":label, "used":r.activated.contains(&p.uid)}]);
                }
            }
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
                    Card(id) => printed(id),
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
            });
            f["strength"] = total.or(c.strength).into();
            if !sources.is_empty() {
                f["strengthSources"] = Value::Array(sources);
            }
        }
        if definition(p.id).and_then(|d| d.ice).is_none() {
            return f;
        }
        let live = g
            .run
            .as_ref()
            .map(|r| r.displayed())
            .filter(|r| r.ice == Some(p.uid));
        if live.is_some() || (p.rezzed && g.runner_state.primary_types.contains(&p.uid)) {
            f["iceTypes"] = Value::Array(
                ["barrier", "code gate", "sentry"]
                    .into_iter()
                    .filter(|t| g.ice_has_type(p, t))
                    .map(Value::from)
                    .collect(),
            );
        }
        f["subs"] = Value::Array(
            run::live_subroutines(g, p)
                .enumerate()
                .map(|(i, sub)| {
                    let status = live.and_then(|r| r.subs.get(i));
                    let mut row = displayed_sub(g, p, i, sub);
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
            p.removed
                .iter()
                .map(|p| (p, "removed"))
                .chain(p.resolving.iter().map(|p| {
                    (
                        p,
                        if self.g.is_set_aside(p.uid) {
                            "aside"
                        } else {
                            "resolving"
                        },
                    )
                }))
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
            let open_grip = owner == Side::Runner
                && (g.corp.scored.iter().any(|p| {
                    definition(p.id)
                        .is_some_and(|d| d.modifiers.contains(&trace7_cards::Modifier::ShowGrip))
                }) || (g.is_tagged()
                    && definition(g.corp.identity.id).is_some_and(|d| {
                        d.modifiers
                            .contains(&trace7_cards::Modifier::OpenGripWhileTagged)
                    })
                    && !g.suppressed(g.corp.identity.uid)));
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
                        if open_grip || seen.is_some_and(|r| r.seen_hq.contains(&p.uid)) {
                            self.face(p, Zone::Revealed)
                        } else {
                            json!({"uid":format!("hidden-{i}")})
                        }
                    })
                    .collect(),
            )
        };
        if owner == Side::Runner && self.seat != owner && !g.runner_state.heap_targets.is_empty() {
            let visible = p
                .discard
                .iter()
                .filter(|card| !g.runner_state.heap_targets.contains(&card.uid))
                .map(|card| self.face(card, Zone::Discard))
                .collect::<Vec<_>>();
            out["discard"] = visible.into();
        } else {
            out["discard"] = self.pile(&p.discard, Zone::Discard);
        }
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
                (g.active == Side::Corp && g.played_double == Some(g.serial)).into();
        } else {
            if self.seat == owner
                && g.active == owner
                && g.runner_state.played_run == Some(g.serial)
            {
                out["playedRunEvent"] = true.into();
            }
            if self.seat == owner
                && g.active == owner
                && g.runner_state.trashable_access == Some(g.serial)
            {
                out["trashableAccess"] = true.into();
            }
            out["tags"] = p.tags.into();
            let price = g.remove_tag_price();
            if price != 2 {
                out["tagPrice"] = price.into();
            }
            out["memory"] = runner::memory(g).into();
            out["maxMemory"] = runner::max_memory(g).into();
            let hand: Vec<_> = g
                .runner_hand_sources()
                .map(|(p, amount)| json!({"id":p.id.name(),"uid":g.handle(p),"amount":amount}))
                .collect();
            let memory: Vec<_> = g
                .runner_sources(g.runner.hand.len())
                .filter(|(_, change)| change.memory != 0)
                .map(|(p, change)| json!({"uid":g.handle(p),"amount":change.memory}))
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
