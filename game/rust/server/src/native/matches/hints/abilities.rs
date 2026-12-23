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
        Cost::Power(n) | Cost::ClickPower(n) => (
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

impl Seat<'_> {
    // A seat may inspect its own public ability, including target availability
    // in its private zones. Bind the handle to the actual copy before asking.
    fn source_requirement(&self, slot: &str, print: PrintId, a: &Ability) -> Option<Value> {
        if !a.once && a.requirement.is_none() {
            return None;
        }
        let owner = self.game.player(print.card().side);
        let source = self
            .game
            .installed()
            .filter(|p| p.rezzed || p.faceup)
            .chain(&owner.scored)
            .chain(std::iter::once(&owner.identity))
            .find(|p| p.id == print && self.game.handle(p) == slot)?;
        if a.once && source.used == Some(self.game.serial) {
            return Some(msg("Already used this turn."));
        }
        let requirement = a.requirement?;
        if self.game.requirement_met(source, requirement) {
            return None;
        }
        Some(match requirement {
            Requirement::AllCentrals => {
                msg("Requires a successful run on each central server this turn.")
            }
            Requirement::OwnTurn => msg("Only during your turn."),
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
            Requirement::DuringRun => msg("Only during a run."),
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
            Requirement::GripInstall(_, _) => msg("No card can be installed now"),
            Requirement::BrokenSubroutine => msg("Requires a broken subroutine on this ice."),
            Requirement::DuringLocalRun => msg("Only during a run on this server."),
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
            Requirement::Archives | Requirement::Rd => msg("No eligible cards"),
            Requirement::OtherServer => msg("Only during a run on another server."),
            Requirement::CanCharge => msg("Requires an installed card with a power counter."),
            Requirement::CanSwap if self.view["run"].is_null() => msg("Only during a run."),
            Requirement::CanSwap => msg("No legal swap with HQ."),
            Requirement::ProgramTrade => msg("Requires an installed program."),
            Requirement::MarkedIce(_) => msg("Only on the chosen ice."),
            Requirement::Grip => msg("No eligible card"),
            Requirement::RunnerScoredCard => msg("Forfeit an agenda"),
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
    ) -> Option<Value> {
        if piece["suppressed"]["until"] == "run"
            && let Some(source) = piece["suppressed"]["source"]
                .as_str()
                .and_then(|s| id(s).ok())
        {
            return Some(json!({
                "key":"{0} · Abilities disabled {1}",
                "args":{"0":{"key":"@card","args":{"0":source.card().title}},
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
        } else if !self.view["window"].is_string() {
            return Some(msg("Requires priority in a paid ability window."));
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
        match a.encounter() {
            Some(Encounter::ManualBreak(accepts)) => {
                let ice = self.encountered_ice()?;
                let (_, id) = printed(ice)?;
                if !accepts(id.card(), ice["strength"].as_i64()? as i16)
                    || self.break_restriction(piece, ice).is_some()
                {
                    return Some(msg("Cannot break with this ability"));
                }
            }
            Some(Encounter::Interface(_) | Encounter::Sweep | Encounter::BreakType { .. }) => {
                let ice = self.encountered_ice()?;
                let class = match a.encounter() {
                    Some(Encounter::BreakType { class, .. }) => class,
                    _ => definition(print)?.breaker?.class,
                };
                if class
                    .subtype()
                    .is_some_and(|kind| !super::breakers::has_type(ice, kind))
                {
                    return Some(msg("Wrong ice subtype."));
                }
                if let Some(reason) = self.break_restriction(piece, ice) {
                    return Some(reason);
                }
                if piece["strength"].as_i64()? < ice["strength"].as_i64()? {
                    return Some(amount("Requires strength {0}.", ice["strength"].as_u64()?));
                }
            }
            Some(Encounter::Break { host_only, .. }) => {
                if host_only && host.is_none_or(|h| self.view["run"]["ice"] != h["uid"]) {
                    return Some(msg("Only on the ice hosting this card."));
                }
                if let Some(reason) = self.break_restriction(piece, self.encountered_ice()?) {
                    return Some(reason);
                }
            }
            Some(Encounter::DerezAfterFullBreak) => {
                if !self.game.all_subroutines_broken() {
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
                let required = self.encountered_ice()?["strength"].as_i64()?;
                if piece["strength"].as_i64()? < required {
                    return Some(amount("Requires strength {0}.", required as u64));
                }
            }
            Some(Encounter::TrashIce { maximum }) => {
                if self.encountered_ice()?["strength"].as_i64()? > i64::from(maximum) {
                    return Some(
                        json!({"key":"Requires ice with strength {0} or less.","args":{"0":maximum}}),
                    );
                }
            }
            Some(ability @ (Encounter::Derez(class) | Encounter::Bypass(class))) => {
                let ice = self.encountered_ice()?;
                let (_, id) = printed(ice)?;
                if class
                    .subtype()
                    .is_some_and(|kind| !super::breakers::has_type(ice, kind))
                {
                    return Some(msg("Wrong ice subtype."));
                }
                if matches!(ability, Encounter::Bypass(_))
                    && definition(id)?.modifiers.contains(&Modifier::NoBypass)
                {
                    return Some(msg("Cannot bypass this ice."));
                }
                if matches!(ability, Encounter::Derez(_))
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
            Some(Encounter::GrantSubtype | Encounter::Weaken(_)) | None => {}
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
            Cost::Pay(n) | Cost::TrashAndPay(n) if n > 0 => {
                let available = self.ability_credits(piece)?;
                if n as u64 > available {
                    return Some(short(credits(n as u64), credits(available)));
                }
            }
            _ => {}
        }
        if let Some(reason) = self.source_requirement(slot, print, a) {
            return Some(reason);
        }
        match a.cost {
            Cost::RemoveTag | Cost::ClickRemoveTag if self.view["runner"]["tags"] == 0 => {
                Some(msg("The Runner must be tagged."))
            }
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
        if self.view["side"] != print.card().side.name() {
            return;
        }
        let Some(d) = definition(print) else { return };
        for a in d.abilities {
            if matches!(a.cost, Cost::Expend { .. }) {
                continue;
            }
            let mode = view::ability_mode(a);
            if rows(&self.view["actions"]).iter().any(|row| {
                row["card"] == slot
                    && row["kind"] == "ability"
                    && row["abilityMode"].as_str() == mode.map(|(name, _)| name)
            }) {
                continue;
            }
            let target = self.printed_requirement(slot, piece, print, a, host);
            let can_highlight = target.is_none() && self.priority && self.phase == "encounter-ice";
            let viruses = self
                .game
                .rig
                .iter()
                .find(|p| p.faceup && self.game.handle(p) == slot)
                .map_or_else(|| counter(piece, "virus"), |p| self.game.viruses(p));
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
            let terms = view::ability_terms(
                a,
                print,
                trace7_live::manual::cards::ability::Counters {
                    runner_resource: self.game.installed_resource(),
                    trashed_program: self.game.trashed_program(),
                    credits: counter(piece, "credit"),
                    viruses,
                    physical_viruses: counter(piece, "virus"),
                    power: counter(piece, "power"),
                    advancement: counter(piece, "advancement"),
                    installed_hq: self.game.installed_hq,
                    bad_pub: self.game.bad_pub,
                    runner_credits: self.game.runner.credits,
                },
            );
            if terms.is_null() {
                continue;
            }
            let is_break = matches!(
                a.encounter(),
                Some(
                    Encounter::Break { .. }
                        | Encounter::BreakType { .. }
                        | Encounter::Interface(_)
                        | Encounter::Sweep
                        | Encounter::ManualBreak(_)
                )
            );
            let ice = &self.view["run"]["ice"];
            let hint = self.add(slot, if is_break { "break" } else { "" }, terms, reason);
            if let Some((name, _)) = mode {
                hint["abilityMode"] = name.into();
            }
            if let Some(order) = a.mode.and_then(|mode| mode.order) {
                hint["abilityOrder"] = order.into();
            }
            if can_highlight && ice.is_string() {
                if is_break {
                    hint["encounterBreak"] = ice.clone();
                } else if matches!(
                    a.encounter(),
                    Some(Encounter::GrantSubtype | Encounter::Weaken(_))
                ) && matches!(a.cost, Cost::Virus(_))
                {
                    hint["encounterAbility"] = ice.clone();
                }
            }
        }
    }
}
