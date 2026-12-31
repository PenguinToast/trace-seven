//! Printed click and paid abilities, including hosted programs.
use super::*;
use trace7_live::manual::cards::{
    Ability, Target,
    ability::{Encounter, Requirement},
};

fn counter(piece: &Value, name: &str) -> i16 {
    piece["counters"][name]
        .as_i64()
        .and_then(|v| v.try_into().ok())
        .unwrap_or(0)
}

fn missing_counter(piece: &Value, cost: Cost) -> Option<Value> {
    let (name, key, n) = match cost {
        Cost::AnyInstalledVirus => return missing_counter(piece, Cost::Virus(1)),
        Cost::Virus(n) | Cost::ClickVirus(n) => (
            "virus",
            if n == 1 {
                "{n} virus counter"
            } else {
                "{n} virus counters"
            },
            n,
        ),
        Cost::Power(n) | Cost::ClickPower(n) | Cost::ClickPowerAndTrash(n) => (
            "power",
            if n == 1 {
                "{n} power counter"
            } else {
                "{n} power counters"
            },
            n,
        ),
        Cost::Advancement(n) | Cost::TrashAndAdvance(n) | Cost::ClickAdvance(n) => (
            "advancement",
            if n == 1 {
                "{n} advancement counter"
            } else {
                "{n} advancement counters"
            },
            n,
        ),
        Cost::Agenda(n) | Cost::ClickAgenda(n) => (
            "agenda",
            if n == 1 {
                "{n} agenda counter"
            } else {
                "{n} agenda counters"
            },
            n,
        ),
        _ => return None,
    };
    (counter(piece, name) < i16::from(n)).then(|| {
        json!({
            "key":"Requires {0} on this card.","args":{"0":{"key":key,"args":{"n":n}}}
        })
    })
}

impl<'a> Seat<'a> {
    // A seat may inspect its own public ability, including target availability
    // in its private zones. Bind the handle to the actual copy before asking.
    fn ability_source(&self, slot: &str, print: PrintId) -> Option<&'a trace7_live::manual::Piece> {
        let owner = self.game.player(print.card().side);
        self.game
            .installed()
            .chain(std::iter::once(&owner.identity))
            .chain(self.game.agenda_ability_sources())
            .find(|p| p.id == print && self.game.handle(p) == slot)
    }

    fn source_requirement(
        &self,
        slot: &str,
        piece: &Value,
        print: PrintId,
        a: &Ability,
    ) -> Option<Value> {
        if !a.once && a.requirement.is_none() && a.extra.is_none() {
            return None;
        }
        let source = self.ability_source(slot, print).filter(|p| {
            p.rezzed || p.faceup || matches!(p.id.card().kind, Kind::Identity | Kind::Agenda)
        })?;
        if a.once && source.used == Some(self.game.serial) {
            return Some(msg("Already used this turn."));
        }
        if self.game.extra_damage_blocked(a) {
            return Some(msg("Ability blocked"));
        }
        let requirement = self
            .game
            .unmet_ability_requirement(source, a.requirement?)?;
        Some(match requirement {
            Requirement::All(_)
            | Requirement::Any(_)
            | Requirement::Hq
            | Requirement::InstallFromHq => msg("No eligible cards"),
            Requirement::ApproachingUnrezzed => msg("No eligible ice"),
            Requirement::RedirectOutermost(_) if self.game.active_run().is_none() => {
                msg("Only during a run.")
            }
            Requirement::RedirectOutermost(_) => msg("Ability blocked"),
            Requirement::AllCentrals => {
                msg("Requires a successful run on each central server this turn.")
            }
            Requirement::OwnTagged | Requirement::OwnRun
                if self.game.active != print.card().side =>
            {
                msg("Only during your turn.")
            }
            Requirement::OwnTagged => msg("The Runner must be tagged."),
            Requirement::OwnRun => msg("Only during a run."),
            Requirement::OwnTurn => msg("Only during your turn."),
            Requirement::ProgramInGrip(_) => {
                json!({"key":"{0} is empty.","args":{"0":msg("Grip")}})
            }
            Requirement::CopyInGrip => msg("Requires a copy in your grip."),
            Requirement::FaceupHostedCopy => msg("Requires a faceup hosted copy."),
            Requirement::HeldCards(1) => msg("Requires a hosted card."),
            Requirement::HeldCards(n) => amount("Requires {0} hosted cards.", n.into()),
            Requirement::GripProgram => msg("No eligible program"),
            Requirement::GripEquipment => msg("No eligible hardware or program in your grip."),
            Requirement::InstallHeld { affordable: true } => msg("No card can be installed now"),
            Requirement::InstallHeld { affordable: false } | Requirement::HostedPile => {
                msg("Requires a hosted card.")
            }
            Requirement::InstallHostedProgram => msg("No eligible installed card"),
            Requirement::MoveHost => msg("No eligible ice"),
            Requirement::RehostTrojan => {
                if !self
                    .game
                    .run
                    .as_ref()
                    .and_then(|r| self.game.server(&r.server))
                    .is_some_and(|s| !s.ice.is_empty())
                {
                    msg("No eligible ice")
                } else {
                    msg("Requires an installed trojan.")
                }
            }
            Requirement::Advancement(n) => {
                let unit = if n == 1 {
                    "{n} advancement counter"
                } else {
                    "{n} advancement counters"
                };
                json!({"key":"Requires {0} on this card.","args":{"0":{"key":unit,"args":{"n":n}}}})
            }
            Requirement::Virus(n) => {
                let unit = if n == 1 {
                    "{n} virus counter"
                } else {
                    "{n} virus counters"
                };
                json!({"key":"Requires {0} on this card.","args":{"0":{"key":unit,"args":{"n":n}}}})
            }
            Requirement::Face(_) => return None,
            Requirement::Untagged => msg("The Runner must be untagged."),
            Requirement::Tagged => msg("The Runner must be tagged."),
            Requirement::BreakerProgram => msg("No eligible program"),
            Requirement::Icebreaker | Requirement::OtherInstalled => {
                msg("No eligible installed card")
            }
            Requirement::SuccessfulCentral => msg("Successful run"),
            Requirement::SuccessfulHq => msg("Requires a successful run on HQ this turn."),
            Requirement::SuccessfulRd => msg("Requires a successful run on R&D this turn."),
            Requirement::BoardTarget => msg(definition(print)?.board_target?.unavailable),
            Requirement::SufferedMeat => msg("Only after suffering damage"),
            Requirement::AfterDamage => msg("Only after suffering damage"),
            Requirement::DamagedByCorp => msg("Requires damage from a Corp card"),
            Requirement::DuringRun => msg("Only during a run."),
            Requirement::AnotherIce => msg("Requires another piece of ice."),
            Requirement::DuringRunOn(server) => {
                if self.game.run.is_some() {
                    msg(&crate::native::matches::language::server_label(server))
                } else {
                    msg("Only during a run.")
                }
            }
            Requirement::AvailableMode(reason) => msg(reason),
            Requirement::RevealFromHqDuringRun(n) => {
                if self.game.run.is_none() {
                    msg("Only during a run.")
                } else if let Some(reason) = missing_counter(piece, Cost::Power(n)) {
                    reason
                } else {
                    msg("HQ is empty.")
                }
            }
            Requirement::DuringOtherRun => msg("Only during a run on another server."),
            Requirement::GripInstall(
                trace7_live::manual::cards::selection::GripInstall::ProgramsDuringRun,
                _,
            ) => {
                if self.game.run.is_none() {
                    msg("Only during a run.")
                } else {
                    msg("No eligible program")
                }
            }
            Requirement::UnusedEquipmentInstall(_) => {
                msg("No eligible hardware or program in your grip.")
            }
            Requirement::GripInstall(_, _) => msg("No card can be installed now"),
            Requirement::BrokenSubroutine => msg("Requires a broken subroutine on this ice."),
            Requirement::CanHostAndRez(_) => msg("No eligible card"),
            Requirement::HeldCredits(n) => {
                json!({"key":"Requires {0} on this card.","args":{"0":credits(n.max(0) as u64)}})
            }
            Requirement::BoostableIce { power, .. } if source.power < i16::from(power) => {
                let key = if power == 1 {
                    "{n} power counter"
                } else {
                    "{n} power counters"
                };
                json!({"key":"Requires {0} on this card.","args":{"0":{"key":key,"args":{"n":power}}}})
            }
            Requirement::BoostableIce { .. } => msg("No eligible ice"),
            Requirement::AfterOperation => msg("Requires an operation."),
            Requirement::MinimumInstalledIce(_, reason) => msg(reason),
            Requirement::LocalRunWithTag | Requirement::LocalRunWithoutClicks
                if !self
                    .game
                    .requirement_met(source, Requirement::DuringLocalRun) =>
            {
                msg("Only during a run on this server.")
            }
            Requirement::LocalRunWithoutClicks => {
                amount("{0} clicks left", self.game.runner.clicks.into())
            }
            Requirement::LocalRunWithTag => msg("Remove 1 tag"),
            Requirement::DuringLocalRun => msg("Only during a run on this server."),
            Requirement::InstalledTarget(reason) => msg(reason),
            Requirement::RunTarget(reason) => {
                if self.game.run.is_none() {
                    msg("Only during a run.")
                } else {
                    msg(reason)
                }
            }
            Requirement::InstalledIce => msg("Unrezzed ice"),
            Requirement::MoveUpgrade => msg("No rezzed upgrade can move."),
            Requirement::OtherRoot { advanceable: true } => {
                msg("No eligible card to advance in this server’s root.")
            }
            Requirement::OtherRoot { advanceable: false } => msg("No eligible cards"),
            Requirement::Threat(n) => amount("Requires Threat {0}.", n as u64),
            Requirement::OncePerRunAtThreat { minimum, .. } => {
                if self.view["run"].is_null() {
                    msg("Only during a run.")
                } else if !self.game.requirement_met(source, Requirement::OncePerRun) {
                    msg("Already used this run.")
                } else {
                    amount("Requires Threat {0}.", minimum as u64)
                }
            }
            Requirement::OncePerRun if self.view["run"].is_null() => msg("Only during a run."),
            Requirement::OncePerRun => msg("once per run"),
            Requirement::AdvancementTarget(
                trace7_live::manual::cards::orders::Placement::Installed,
            ) => msg("No eligible installed card"),
            Requirement::ApproachingRezzed(_)
            | Requirement::AdvancementTarget(
                trace7_live::manual::cards::orders::Placement::AdvanceableIce,
            ) => msg("No eligible ice"),
            Requirement::AdvancementTarget(_) => msg("No eligible cards"),
            Requirement::Archives
            | Requirement::Rd
            | Requirement::TemporaryRezTarget
            | Requirement::InstallableIce => msg("No eligible cards"),
            Requirement::OtherServer => msg("Only during a run on another server."),
            Requirement::CanCharge => msg("Requires an installed card with a power counter."),
            Requirement::CanSwap if self.view["run"].is_null() => msg("Only during a run."),
            Requirement::CanSwap => msg("No legal swap with HQ."),
            Requirement::ProgramTrade => msg("Requires an installed program."),
            Requirement::SelectedServer => msg("Choose a server"),
            Requirement::MarkedIce(_) => msg("Only on the chosen ice."),
            Requirement::OutsideRun => msg("Only outside a run."),
            Requirement::HostedAgenda
            | Requirement::Grip
            | Requirement::MatchingAgenda
            | Requirement::RecoverableAgenda
            | Requirement::AffordableAgenda => msg("No eligible card"),
            Requirement::SpendableAgenda => msg("No agenda counters"),
            Requirement::RunnerScoredCard => msg("Forfeit an agenda"),
            Requirement::RecoverFaction => msg("No eligible card"),
            Requirement::ForfeitableAgenda => msg("Forfeit an agenda"),
            Requirement::RunnerBelow(n) => amount("Runner needs fewer than {0}₡.", n as u64),
            Requirement::ForfeitToReplay => msg("No eligible cards"),
            Requirement::UnrezzedCard => msg("No eligible cards"),
            Requirement::HeapProgram => msg("No eligible program"),
            Requirement::Heap | Requirement::Stack => {
                let zone = if requirement == Requirement::Heap {
                    "Heap"
                } else {
                    "Stack"
                };
                json!({"key":"{0} is empty.","args":{"0":msg(zone)}})
            }
        })
    }

    fn printed_requirement(
        &self,
        slot: &str,
        piece: &Value,
        print: PrintId,
        a: &Ability,
        host: Option<&Value>,
        strength_gap: &mut bool,
    ) -> Option<Value> {
        if let Some(p) = self.ability_source(slot, print) {
            if let Some(hosted) = self.game.host_suppressor(p.uid) {
                return Some(
                    json!({"key":"{0} · Only printed subroutines remain while hosted","args":{"0":view::printed_title(hosted.id)}}),
                );
            }
            if a.cost.clicks().is_some()
                && let Some(source) =
                    self.game
                        .repeated_action_source(&trace7_live::manual::Action::Ability {
                            uid: p.uid,
                            index: a.id,
                        })
            {
                return Some(super::named_reason(
                    source.print,
                    "Requires a different action this turn.",
                ));
            }
        }
        if piece["suppressed"]["until"] == "run"
            && let Some(source) = piece["suppressed"]["source"]
                .as_str()
                .and_then(|s| id(s).ok())
        {
            return Some(json!({
                "key":"{0} · Abilities disabled {1}",
                "args":{"0":view::printed_title(source),
                        "1":msg("while this run targets this server")}
            }));
        }
        if piece["facedown"] == true {
            return Some(msg("Abilities require this card to be rezzed."));
        }
        if let Some(n) = a.cost.clicks() {
            if let Some(reason) = self.click_reason(None, n.into()) {
                return Some(reason);
            }
        } else if let Some(reason) = self.closed_ability() {
            return Some(reason);
        }
        if a.encounter().is_some() && self.phase != "encounter-ice" {
            return Some(msg("Only while encountering ice."));
        }
        if let Some(target) = a.run_target()
            && !self.game.has_run_target(target)
        {
            match target {
                Target::Remote => return Some(msg("Requires a remote server.")),
                Target::UnrunCentral => {
                    return Some(msg("You have run every central server this turn."));
                }
                _ => (),
            }
        }
        if a.encounter().is_some_and(Encounter::requires_derez)
            && let Some(ice) = self.game.run.as_ref().and_then(|r| r.ice)
            && !self.game.can_derez(ice)
        {
            return Some(msg("No eligible ice"));
        }
        match a.encounter() {
            Some(Encounter::BreakExcept) => {
                let ice = self.encountered_ice?;
                let source = self.game.rig.iter().find(|p| self.game.handle(p) == slot)?;
                if self.game.break_exceptions(source.uid).next().is_none()
                    || self.break_restriction(piece, ice).is_some()
                {
                    return Some(msg("Cannot break with this ability"));
                }
            }
            Some(Encounter::ManualBreak(accepts)) => {
                let ice = self.encountered_ice?;
                let (_, id) = printed(ice)?;
                if !accepts(id.card(), ice["strength"].as_i64()? as i16)
                    || self.break_restriction(piece, ice).is_some()
                {
                    return Some(msg("Cannot break with this ability"));
                }
            }
            Some(
                Encounter::Interface(_)
                | Encounter::PerRow(_)
                | Encounter::Sweep
                | Encounter::BreakType { .. },
            ) => {
                let ice = self.encountered_ice?;
                let accepts = |class: trace7_live::manual::cards::Class| {
                    class
                        .subtype()
                        .is_none_or(|kind| super::breakers::has_type(ice, kind))
                };
                let permitted = match a.encounter() {
                    Some(Encounter::BreakType { class, .. }) => {
                        let declared = self
                            .game
                            .rig
                            .iter()
                            .find(|p| self.game.handle(p) == slot)
                            .and_then(|p| self.game.declared_class(p));
                        class.accepts(declared, accepts)
                    }
                    Some(Encounter::PerRow(cost)) => {
                        accepts(cost.class(definition(print)?.breaker?.class))
                    }
                    _ => accepts(definition(print)?.breaker?.class),
                };
                if !permitted {
                    return Some(msg("Wrong ice subtype."));
                }
                if let Some(reason) = self.break_restriction(piece, ice) {
                    return Some(reason);
                }
                if piece["strength"].as_i64()? < ice["strength"].as_i64()? {
                    *strength_gap = true;
                    return Some(amount("Requires strength {0}.", ice["strength"].as_u64()?));
                }
            }
            Some(Encounter::BreakEdge(edge)) => {
                let ice = self.encountered_ice?;
                let rows = ice["subs"].as_array()?;
                if edge
                    .index(rows.len())
                    .is_none_or(|i| rows[i]["broken"] == true || rows[i]["fired"] == true)
                {
                    return Some(msg("No available subroutines"));
                }
                if let Some(reason) = self.break_restriction(piece, ice) {
                    return Some(reason);
                }
            }
            Some(Encounter::Break { host_only, .. }) => {
                if matches!(a.requirement, Some(Requirement::MarkedIce(_)))
                    && let Some(reason) = self.source_requirement(slot, piece, print, a)
                {
                    return Some(reason);
                }
                if host_only && host.is_none_or(|h| self.view["run"]["ice"] != h["uid"]) {
                    return Some(msg("Only on the ice hosting this card."));
                }
                if let Some(reason) = self.break_restriction(piece, self.encountered_ice?) {
                    return Some(reason);
                }
            }
            Some(Encounter::DerezForPower { .. }) => {}
            Some(Encounter::DerezAfterFullBreak) => {
                if !self.game.fully_broken_this_encounter() {
                    return Some(msg("Break all subroutines"));
                }
            }
            Some(Encounter::ReturnAfterFullBreak(class)) => {
                let source = self.game.rig.iter().find(|p| self.game.handle(p) == slot)?;
                if !self.game.fully_broken_by(source.uid, class) {
                    return Some(msg("Breaking is prevented."));
                }
            }
            Some(Encounter::WeakenIfStrong(_)) => {
                let required = self.encountered_ice?["strength"].as_i64()?;
                if piece["strength"].as_i64()? < required {
                    return Some(amount("Requires strength {0}.", required as u64));
                }
            }
            Some(Encounter::TrashIce { maximum }) => {
                if self.encountered_ice?["strength"].as_i64()? > i64::from(maximum) {
                    return Some(
                        json!({"key":"Requires ice with strength {0} or less.","args":{"0":maximum}}),
                    );
                }
            }
            Some(
                ability @ (Encounter::Derez(class)
                | Encounter::PreventEnd(class)
                | Encounter::Bypass { class, .. }),
            ) => {
                let ice = self.encountered_ice?;
                let (_, id) = printed(ice)?;
                if class
                    .subtype()
                    .is_some_and(|kind| !super::breakers::has_type(ice, kind))
                {
                    return Some(msg("Wrong ice subtype."));
                }
                if matches!(ability, Encounter::Bypass { .. })
                    && definition(id)?.modifiers.contains(&Modifier::NoBypass)
                {
                    return Some(msg("Cannot bypass this ice."));
                }
                if matches!(ability, Encounter::PreventEnd(_))
                    && self
                        .game
                        .run
                        .as_ref()
                        .is_some_and(|r| r.subroutine_end_prevented())
                {
                    return Some(msg("Already active."));
                }
                if matches!(ability, Encounter::Derez(_) | Encounter::PreventEnd(_))
                    && piece["strength"].as_i64()? < ice["strength"].as_i64()?
                {
                    return Some(amount("Requires strength {0}.", ice["strength"].as_u64()?));
                }
            }
            Some(Encounter::BoostBreaker { allow_ai, .. }) => {
                if self.game.boost_targets(allow_ai).next().is_none() {
                    return Some(msg("No eligible card"));
                }
            }
            Some(Encounter::Infect(class)) => {
                let ice = self.encountered_ice?;
                if class
                    .subtype()
                    .is_some_and(|kind| !super::breakers::has_type(ice, kind))
                {
                    return Some(msg("Wrong ice subtype."));
                }
            }
            Some(Encounter::SwapAdjacent(class)) => {
                let ice = self.encountered_ice?;
                if class
                    .subtype()
                    .is_some_and(|kind| !super::breakers::has_type(ice, kind))
                    || self.game.encounter_neighbors().next().is_none()
                {
                    return Some(msg("No eligible ice"));
                }
            }
            Some(Encounter::GrantSubtype | Encounter::Weaken(_) | Encounter::BoostSelf(_))
            | None => {}
        }
        // Counter and payment checks precede target availability. A once-per-turn
        // click ability checks usage before quoting its additional credit cost.
        match a.cost {
            Cost::Agenda(_)
            | Cost::ClickAgenda(_)
            | Cost::Advancement(_)
            | Cost::TrashAndAdvance(_) => {
                if let Some(reason) = missing_counter(piece, a.cost) {
                    return Some(reason);
                }
            }
            Cost::Stealth(n) => {
                let p = self.game.rig.iter().find(|p| self.game.handle(p) == slot)?;
                let available = funding::stealth(self.game, p.uid);
                if available < n {
                    let price = |n| json!({"key":if n == 1 { "{n} stealth credit" } else { "{n} stealth credits" }, "args":{"n":n}});
                    return Some(short(price(n), price(available)));
                }
            }
            Cost::Pay(n) | Cost::TrashAndPay(n) | Cost::ClickThenPay(n)
                if n > 0
                    && (!matches!(a.cost, Cost::ClickThenPay(_))
                        || !print.card().side.is_corp()) =>
            {
                let available = self.ability_credits(piece)?;
                if n as u64 > available {
                    return Some(short(credits(n as u64), credits(available)));
                }
            }
            _ => {}
        }
        if let Some(reason) = self.source_requirement(slot, piece, print, a) {
            return Some(reason);
        }
        match a.cost {
            Cost::RemoveTag | Cost::ClickRemoveTag if self.view["runner"]["tags"] == 0 => {
                Some(msg("The Runner must be tagged."))
            }
            Cost::ClickThenPay(_) if !print.card().side.is_corp() => None,
            Cost::ClickThenPay(n) | Cost::ClickAndPay(n) => {
                self.pool_reason(u64::try_from(n).ok()?)
            }
            _ => None,
        }
    }

    pub(super) fn abilities(
        &mut self,
        slot: &str,
        piece: &Value,
        print: PrintId,
        host: Option<&Value>,
    ) {
        let actor = match self.view["side"].as_str() {
            Some("corp") => trace7_live::manual::Side::Corp,
            Some("runner") => trace7_live::manual::Side::Runner,
            _ => return,
        };
        let Some(source) = self.ability_source(slot, print) else {
            return;
        };
        let Some(d) = definition(self.game.ability_print(source)) else {
            return;
        };
        let counters = self.game.ability_counters(source);
        for a in d.abilities {
            if !a.usable(print.card().side, actor)
                || a.requirement.is_some_and(|r| {
                    matches!(r, Requirement::Face(_)) && !self.game.requirement_met(source, r)
                })
                || matches!(a.cost, Cost::Expend { .. })
            {
                continue;
            }
            let is_break = matches!(
                a.encounter(),
                Some(
                    Encounter::Break { .. }
                        | Encounter::BreakType { .. }
                        | Encounter::Interface(_)
                        | Encounter::Sweep
                        | Encounter::BreakExcept
                        | Encounter::PerRow(_)
                        | Encounter::BreakEdge(_)
                        | Encounter::ManualBreak(_)
                )
            );
            let mode = view::ability_mode(a);
            if self.menu().iter().any(|row| {
                row["card"] == slot
                    && row["kind"] == "ability"
                    && (!is_break || row["breakCount"].is_number())
                    && row["abilityMode"].as_str() == mode.map(|(name, _)| name)
            }) {
                continue;
            }
            let mut strength_gap = false;
            let target = self.printed_requirement(slot, piece, print, a, host, &mut strength_gap);
            let can_highlight = (target.is_none() || strength_gap)
                && self.priority
                && self.phase == "encounter-ice";
            let viruses = counters.viruses;
            let Some(reason) = target
                .or_else(|| match a.cost {
                    Cost::TrashGrip if self.game.runner.hand.is_empty() => {
                        Some(json!({"key":"{0} is empty.","args":{"0":{"key":"Grip"}}}))
                    }
                    Cost::AnyInstalledVirus
                        if self.game.rig.iter().any(|p| p.faceup && p.virus > 0) =>
                    {
                        None
                    }
                    Cost::Virus(n) | Cost::ClickVirus(n) if viruses >= i16::from(n) => None,
                    _ => missing_counter(piece, a.cost),
                })
                .or_else(|| {
                    (!self.priority).then(|| msg("Requires priority in a paid ability window."))
                })
            else {
                continue;
            };
            let mut terms = view::ability_terms(a, print, counters);
            if terms.is_null() {
                continue;
            }
            if let Some(detail) = self
                .game
                .ability_boost_duration(source.uid, source.uid, a)
                .and_then(view::boost_detail)
            {
                terms["detail"] = msg(detail);
            }
            let ice = &self.view["run"]["ice"];
            let highlight = self.priority
                && self.phase == "encounter-ice"
                && self
                    .game
                    .blocked_quick_target(source, (a.quote)(counters).blocked_at_ice)
                    .is_some_and(|target| ice == &self.game.handle(target));
            let hint = self.add(slot, if is_break { "break" } else { "" }, terms, reason);
            if let Some((name, _)) = mode {
                hint["abilityMode"] = name.into();
            }
            if let Some(order) = a.mode.and_then(|mode| mode.order) {
                hint["abilityOrder"] = order.into();
            }
            if can_highlight && ice.is_string() && is_break {
                hint["encounterBreak"] = ice.clone();
            } else if highlight {
                hint["encounterAbility"] = ice.clone();
            }
        }
    }
}
