//! Card selections that interrupt a fired row. An offer is always built
//! from the current board. Resume the encounter before applying the effect,
//! so nested choices do not repeat the row.
use super::encounter::continue_firing;
use super::*;
use trace7_cards::ice::{InstallFrom, Pick as Target, Trash, TrashChoice, TrashTarget};

impl Game {
    /// A suspended instruction already chose its source, player and trash
    /// rule. A later copy, even of the same print, cannot own the answer.
    pub(crate) fn validate_trash_choice(&self) -> Result<()> {
        let Some(run) = self
            .run
            .as_ref()
            .filter(|run| self.phase == crate::Phase::Run && run.phase == Window::SelectTrash)
        else {
            return Ok(());
        };
        let source = run.focus.ok_or("Missing trash source")?;
        let rule = run.trash.ok_or("Missing trash rule")?;
        if rule.chooser != self.side || self.piece(source).is_none() {
            return Err("Invalid trash choice owner");
        }
        if let Some(crate::Cause::Subroutine(ice)) = self.queue.origin().map(|cause| cause.cause)
            && source != ice.uid
        {
            return Err("Wrong firing ice");
        }
        Ok(())
    }

    /// A forced destination is the server of the firing ice, which can
    /// differ from the attacked server during a nested encounter.
    pub fn fixed_ice_install(&self) -> Option<(&str, i16)> {
        let r = self.run.as_ref()?;
        if r.phase != Window::Install || r.install_source != InstallFrom::FreeIceFromHq {
            return None;
        }
        fixed_site(self, r.focus?)
    }

    /// A copied instruction may use a different physical ice from the one
    /// being encountered. Only an installed layer can anchor an inward slot.
    pub fn inward_ice_install(&self) -> Option<(&str, Uid)> {
        let r = self.run.as_ref()?;
        if r.phase != Window::InwardInstall {
            return None;
        }
        let source = r.focus?;
        let (server, _) = position(self, source)?;
        Some((server, source))
    }
}

fn fixed_site(g: &Game, source: Uid) -> Option<(&str, i16)> {
    let server = if let Some((site, _)) = position(g, source) {
        site
    } else {
        // An arrow fired from Archives can name that server even though it
        // has no installed layer. A trash cost on the current ice instead
        // leaves the encounter at its original server while the arrow fires.
        let r = g.run.as_ref()?;
        g.corp
            .discard
            .iter()
            .find(|p| p.uid == source && p.faceup && p.id.card().kind == Kind::Ice)?;
        if r.ice == Some(source) {
            &r.server
        } else {
            "archives"
        }
    };
    Some((server, g.designated_install_tax(server)))
}

fn installable(g: &Game, source: InstallFrom, focus: Option<Uid>) -> impl Iterator<Item = &Piece> {
    use crate::corp::install::fits;
    let hand = !matches!(
        source,
        InstallFrom::Archives | InstallFrom::FreeIceFromArchives
    );
    let discard = !matches!(
        source,
        InstallFrom::Hq
            | InstallFrom::FreeIceFromHq
            | InstallFrom::FreeOtherIce
            | InstallFrom::FreeProtectOther
    );
    let new_remote = g.can_create_remote();
    let fixed = focus
        .filter(|_| source == InstallFrom::FreeIceFromHq)
        .and_then(|uid| fixed_site(g, uid));
    g.corp
        .hand
        .iter()
        .filter(move |_| hand)
        .chain(g.corp.discard.iter().filter(move |_| discard))
        .filter(move |p| {
            if matches!(
                source,
                InstallFrom::FreeIceFromHq
                    | InstallFrom::FreeIceFromArchives
                    | InstallFrom::FreeOtherIce
                    | InstallFrom::FreeProtectOther
            ) && p.id.card().kind != Kind::Ice
            {
                return false;
            }
            if source == InstallFrom::FreeIceFromHq {
                return fixed.is_some_and(|(site, price)| {
                    g.install_destinations(p).any(|(id, _)| id == site)
                        && g.affordable_site(p.id, site, price)
                });
            }
            (new_remote && fits(p, "new")) || g.servers.iter().any(|site| fits(p, &site.id))
        })
}

pub(super) fn options(g: &Game, r: &Run, out: &mut Vec<Action>) {
    match r.phase {
        Window::Pick(pick) => match pick {
            Target::Advance => out.extend(
                g.servers
                    .iter()
                    .flat_map(|s| s.root.iter().chain(&s.ice))
                    .chain(&g.rig)
                    .map(|p| Action::Select(p.uid)),
            ),
            Target::TrashGrip => out.extend(g.runner.hand.iter().map(|p| Action::Select(p.uid))),
            Target::RemoveHeap { .. } => {
                out.extend(g.runner.discard.iter().map(|p| Action::Select(p.uid)))
            }
            Target::TopFromHq | Target::ReturnToDeck | Target::ShuffleIntoDeck => {
                out.extend(g.corp.hand.iter().map(|p| Action::Select(p.uid)));
                if pick == Target::ShuffleIntoDeck {
                    out.extend(g.corp.discard.iter().map(|p| Action::Select(p.uid)));
                }
                out.push(Action::Encounter(Choice::Decline));
            }
        },
        Window::SelectTrash => {
            out.extend(
                g.rig
                    .iter()
                    .filter(|p| {
                        r.trash
                            .is_some_and(|rule| g.can_target_for_trash(rule.target, p))
                    })
                    .map(|p| Action::Select(p.uid)),
            );
            if r.trash.is_some_and(|rule| {
                matches!(
                    rule.alternative,
                    TrashChoice::SelectOrEnd
                        | TrashChoice::DeclineEnds
                        | TrashChoice::PayOrEnd { .. }
                )
            }) {
                out.push(Action::Encounter(Choice::EndRun));
            } else if r
                .trash
                .is_some_and(|rule| rule.alternative == TrashChoice::DeclineCore)
            {
                out.push(Action::Encounter(Choice::Decline));
            }
        }
        Window::Install => {
            out.extend(installable(g, r.install_source, r.focus).map(|p| Action::Select(p.uid)));
            if r.install_source != InstallFrom::Archives {
                out.push(Action::Encounter(Choice::Decline));
            }
        }
        Window::InstallAt => {
            if let Some(p) = r.installing.and_then(|uid| g.piece(uid)) {
                if matches!(
                    r.install_source,
                    InstallFrom::FreeFromHqOrArchives
                        | InstallFrom::FreeIceFromArchives
                        | InstallFrom::FreeOtherIce
                        | InstallFrom::FreeProtectOther
                ) {
                    use crate::corp::install::Destinations;
                    let destinations = match r.install_source {
                        InstallFrom::FreeOtherIce | InstallFrom::FreeProtectOther => {
                            Destinations::Servers
                        }
                        _ => Destinations::Any,
                    };
                    let excluded = (destinations == Destinations::Servers)
                        .then(|| {
                            let source = r.focus?;
                            position(g, source).map(|(server, _)| server).or_else(|| {
                                // A borrowed subroutine can originate from an
                                // archived copy, with no installed ice position.
                                g.corp
                                    .discard
                                    .iter()
                                    .any(|p| p.uid == source)
                                    .then_some("archives")
                            })
                        })
                        .flatten();
                    out.extend(
                        g.install_locations(p, destinations)
                            .filter(|(server, _)| Some(server.as_ref()) != excluded)
                            .map(|(server, _)| Action::Install {
                                uid: p.uid,
                                server: Some(server.into_owned()),
                                cost: 0,
                            }),
                    );
                } else {
                    g.install_options(p, out);
                }
            }
        }
        _ => {}
    }
}

pub(super) fn pick(g: &mut Game, source: Uid, pick: Target) -> Result<()> {
    let unavailable = match pick {
        Target::Advance => false,
        Target::TrashGrip => g.runner.hand.is_empty(),
        Target::RemoveHeap { .. } => g.runner.discard.is_empty() || g.heap_locked(),
        Target::TopFromHq | Target::ReturnToDeck => g.corp.hand.is_empty(),
        Target::ShuffleIntoDeck => g.corp.hand.is_empty() && g.corp.discard.is_empty(),
    };
    if !unavailable {
        let r = current(g)?;
        r.open(Window::Pick(pick));
        r.focus = Some(source);
        g.side = if pick == Target::TrashGrip {
            Side::Runner
        } else {
            Side::Corp
        };
    }
    Ok(())
}

pub(super) fn apply(g: &mut Game, a: Action) -> Result<()> {
    use Action::Encounter;
    use Window::*;
    match (active(g)?.phase, a) {
        (TrashProgram | SelectTrash, Encounter(Choice::EndRun)) => {
            let source = active(g)?.focus.ok_or("Missing run stop source")?;
            continue_firing(g)?;
            super::end_from_card(g, source)?;
        }
        (TrashProgram, Encounter(Choice::TakeDamage(n))) => {
            let source = active(g)?.focus.ok_or("Missing damage source")?;
            continue_firing(g)?;
            g.damage_from(source, n.into(), trace7_cards::behavior::Damage::Net)?;
        }
        (SelectTrash, Encounter(Choice::Decline)) => {
            let r = current(g)?;
            let source = r.focus.ok_or("Missing damage source")?;
            r.trash = None;
            continue_firing(g)?;
            g.damage_from(source, 1, trace7_cards::behavior::Damage::Core)?;
        }
        (TrashProgram, Encounter(Choice::Mill(n))) => {
            let r = current(g)?;
            r.trash = None;
            let source = r.focus.ok_or("Missing mill source")?;
            continue_firing(g)?;
            g.effects(
                Side::Runner,
                source,
                &[Effect::TrashStack {
                    by: Side::Runner,
                    count: n,
                }],
            )?;
        }
        (TrashProgram, Encounter(Choice::TrashProgram)) => {
            let r = current(g)?;
            if r.trash
                .is_some_and(|rule| rule.alternative == TrashChoice::SelectOrEnd)
            {
                r.trash = None;
                continue_firing(g)?;
            } else {
                r.phase = SelectTrash;
            }
        }
        (SelectTrash, Action::Select(uid)) => {
            let r = current(g)?;
            // The effect stack resolves the payout after any trash triggers.
            let rule = r.trash.take().ok_or("Missing trash rule")?;
            let source = r.focus.ok_or("Missing trash source")?;
            continue_firing(g)?;
            after_trash(g, source, rule)?;
            if matches!(
                rule.alternative,
                TrashChoice::PayOrEnd { .. } | TrashChoice::DeclineCore
            ) {
                g.trash_as_cost(uid)?;
            } else if rule.chooser == Side::Corp {
                g.trash_from_subroutine(uid, source)?;
            } else {
                g.trash_by(rule.chooser, uid)?;
            }
        }
        (
            Pick(Target::TopFromHq | Target::ReturnToDeck | Target::ShuffleIntoDeck),
            Encounter(Choice::Decline),
        ) => continue_firing(g)?,
        (Pick(pick), Action::Select(uid)) => {
            continue_firing(g)?;
            match pick {
                Target::Advance => g.place_advancement(uid, 1)?,
                Target::TrashGrip => g.trash_by(Side::Runner, uid)?,
                Target::RemoveHeap { announce } => {
                    if g.heap_locked() || !g.runner.discard.iter().any(|p| p.uid == uid) {
                        return Err("Missing heap target");
                    }
                    let p = g.take(uid)?;
                    let reason = if announce {
                        crate::cards::Removal::RemoveTarget
                    } else {
                        crate::cards::Removal::Cleanup
                    };
                    g.place_removed(p, crate::Location::Discard, reason);
                }
                Target::TopFromHq => g.place_hand_on_deck(uid)?,
                Target::ReturnToDeck => {
                    g.place_hand_on_deck(uid)?;
                    g.record_occurrence(crate::Occurrence::DeckOrder {
                        side: Side::Corp,
                        actor: Side::Corp,
                        bottom: false,
                        public: None,
                    });
                }
                Target::ShuffleIntoDeck => {
                    let mut p = g.take(uid)?;
                    p.faceup = false;
                    g.rotate(&mut p);
                    g.corp.deck.insert(0, p);
                    g.shuffle(Side::Corp);
                }
            }
        }
        (Install, Encounter(Choice::Decline)) => continue_firing(g)?,
        (Install, Action::Select(uid)) => {
            let r = current(g)?;
            if r.install_source == InstallFrom::FreeIceFromHq {
                let (site, price) = g.fixed_ice_install().ok_or("Missing installation site")?;
                let server = site.to_owned();
                continue_firing(g)?;
                g.install_corp(uid, server, price)?;
            } else {
                r.installing = Some(uid);
                r.phase = InstallAt;
            }
        }
        (
            InstallAt,
            Action::Install {
                uid,
                server: Some(server),
                cost,
            },
        ) => {
            current(g)?.installing = None;
            continue_firing(g)?;
            g.install_corp(uid, server, cost)?;
        }
        (InwardInstall, Encounter(choice)) => {
            let r = active(g)?;
            let source = r.focus.ok_or("Missing inward install source")?;
            let lease = r.install_source == InstallFrom::InwardTemporaryBioroid;
            continue_firing(g)?;
            if let Choice::InstallIce(uid) = choice
                && let Some((site, index)) = position(g, source)
            {
                let site = site.to_owned();
                if lease {
                    g.effects(
                        Side::Corp,
                        source,
                        &[Effect::Corp(trace7_cards::CorpEffect::Orders(
                            trace7_cards::Orders::LeaseInward(uid),
                        ))],
                    )?;
                }
                g.install_inward(uid, &site, index)?;
            }
        }

        _ => return Err("Invalid encounter selection"),
    }
    Ok(())
}

pub(super) fn trash_all(g: &mut Game, source: Uid, target: TrashTarget) -> Result<()> {
    let targets: Vec<_> = g
        .rig
        .iter()
        .filter(|p| g.can_target_for_trash(target, p))
        .map(|p| p.uid)
        .collect();
    for uid in targets {
        if g.rig.iter().any(|p| p.uid == uid) {
            g.trash_from_subroutine(uid, source)?;
        }
    }
    Ok(())
}

impl Game {
    /// Charge direct Corp trashes after rig protection. A borrowed instruction
    /// belongs to the firing copy, whose own static text sets its allowance.
    pub(crate) fn spend_ice_trash(&mut self, source: Uid) -> bool {
        let limited = self.piece(source).is_some_and(|p| {
            definition(p.id).is_some_and(|d| {
                d.modifiers
                    .contains(&trace7_cards::Modifier::SingleRigTrashPerEncounter)
            })
        });
        if !limited || self.suppressed(source) {
            return true;
        }
        let Some(r) = self.run.as_mut() else {
            return true;
        };
        if r.spent_trash.contains(&source) {
            return false;
        }
        r.spent_trash.push(source);
        true
    }
}

pub(super) fn trash(g: &mut Game, uid: Uid, rule: Trash) -> Result<()> {
    if rule.chooser == Side::Corp && active(g)?.spent_trash.contains(&uid) && !g.suppressed(uid) {
        return Ok(());
    }
    let eligible = g.rig.iter().any(|p| g.can_target_for_trash(rule.target, p));
    if !eligible {
        match rule.alternative {
            TrashChoice::EndOrTrash | TrashChoice::DeclineEnds | TrashChoice::PayOrEnd { .. } => {
                return super::end_from_card(g, uid);
            }
            TrashChoice::Mill(n) => {
                return g.effects(
                    Side::Runner,
                    uid,
                    &[Effect::TrashStack {
                        by: Side::Runner,
                        count: n,
                    }],
                );
            }
            TrashChoice::None | TrashChoice::ThenEnd => return after_trash(g, uid, rule),
            TrashChoice::DeclineCore => {
                return g.damage_from(uid, 1, trace7_cards::behavior::Damage::Core);
            }
            TrashChoice::SelectOrEnd => (),
        }
    }
    let stack = g.runner.deck.len();
    let r = current(g)?;
    r.trash = Some(rule);
    if let TrashChoice::Mill(n) = rule.alternative
        && stack >= usize::from(n)
    {
        r.ask(
            Window::TrashProgram,
            uid,
            [Choice::TrashProgram, Choice::Mill(n)],
        );
    } else if !eligible || rule.alternative == TrashChoice::EndOrTrash {
        r.ask(
            Window::TrashProgram,
            uid,
            [Choice::EndRun, Choice::TrashProgram],
        );
    } else {
        r.open(Window::SelectTrash);
        r.focus = Some(uid);
    }
    g.side = rule.chooser;
    Ok(())
}
fn after_trash(g: &mut Game, source: Uid, rule: Trash) -> Result<()> {
    if rule.alternative == TrashChoice::ThenEnd {
        g.effects(
            Side::Corp,
            source,
            &[Effect::Corp(trace7_cards::CorpEffect::EndRun)],
        )?;
    }
    if rule.gain != 0 {
        g.effects(Side::Corp, source, &[Effect::Gain(rule.gain)])?;
    }
    if rule.trash_source {
        g.effects(Side::Corp, source, &[Effect::TrashSelf])?;
    }
    Ok(())
}

pub(crate) fn install(g: &mut Game, uid: Uid, source: InstallFrom) -> Result<()> {
    if matches!(
        source,
        InstallFrom::InwardFromHq | InstallFrom::InwardTemporaryBioroid
    ) {
        return inward_from(g, uid, source);
    }
    if installable(g, source, Some(uid)).next().is_none() {
        return Ok(());
    }
    let r = current(g)?;
    r.install_source = source;
    r.open(Window::Install);
    r.focus = Some(uid);
    g.side = Side::Corp;
    Ok(())
}

fn position(g: &Game, uid: Uid) -> Option<(&str, usize)> {
    g.servers.iter().find_map(|s| {
        s.ice
            .iter()
            .position(|p| p.uid == uid)
            .map(|index| (s.id.as_str(), index))
    })
}

pub(super) fn inward(g: &mut Game, uid: Uid) -> Result<()> {
    inward_from(g, uid, InstallFrom::HqOrArchives)
}

fn inward_from(g: &mut Game, uid: Uid, source: InstallFrom) -> Result<()> {
    let Some((site, _)) = position(g, uid) else {
        return Ok(());
    };
    let mut choices = g
        .corp
        .hand
        .iter()
        .chain(
            g.corp
                .discard
                .iter()
                .filter(|_| source != InstallFrom::InwardFromHq),
        )
        .filter(|p| {
            p.id.card().kind == Kind::Ice
                && (source != InstallFrom::InwardTemporaryBioroid || g.corp_has_type(p, "bioroid"))
                && g.install_destinations(p).any(|(server, _)| server == site)
        })
        .map(|p| Choice::InstallIce(p.uid))
        .collect::<Vec<_>>();
    if !choices.is_empty() {
        choices.push(Choice::Decline);
        current(g)?.install_source = source;
        current(g)?.ask(Window::InwardInstall, uid, choices);
        g.side = Side::Corp;
    }
    Ok(())
}

/// Retain the two physical installations separately. Trashing one of
/// them or derezzing a card does not cancel the other end-of-run clause.
pub(crate) fn lease_inward(g: &mut Game, source: Uid, target: Uid) -> Result<()> {
    let Some(card) = g.installed().find(|p| p.uid == target) else {
        return Ok(());
    };
    let paid = card.rezzed;
    let destination = crate::Source::from(card);
    if !paid
        && (g.rez_locked(target) || !g.ice_rez_available(0) || g.rez_minimum(card.id, 0).is_err())
    {
        return Ok(());
    }
    if let Some(source) = g.piece(source).map(crate::Source::from)
        && let Some(r) = &mut g.run
        && !r.off_run()
    {
        r.leased.push((source, destination));
    }
    if !paid {
        g.rez(target, 0)?;
    }
    Ok(())
}

pub(super) fn release_inward(g: &mut Game) -> Result<()> {
    let (source, target) = current(g)?.leased.remove(0);
    let installed = |g: &Game, saved: crate::Source| {
        g.servers
            .iter()
            .flat_map(|s| &s.ice)
            .any(|p| p.uid == saved.uid && p.handle == saved.handle)
    };
    if installed(g, target) {
        g.effects(Side::Corp, source.uid, &[Effect::DerezTarget(target.uid)])?;
    }
    if installed(g, source) {
        g.trash_by(crate::Side::Corp, source.uid)?;
    }
    Ok(())
}
