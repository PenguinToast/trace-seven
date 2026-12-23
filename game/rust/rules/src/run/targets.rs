//! Card selections that interrupt a fired row. An offer is always built
//! from the current board. Resume the encounter before applying the effect,
//! so nested choices do not repeat the row.
use super::encounter::continue_firing;
use super::*;
use trace7_cards::ice::{InstallFrom, Pick as Target, Trash, TrashChoice, TrashTarget};

fn installable(g: &Game, source: InstallFrom) -> impl Iterator<Item = &Piece> {
    use crate::corp::install::fits;
    let hand = source != InstallFrom::Archives;
    let discard = !matches!(source, InstallFrom::Hq | InstallFrom::FreeIceFromHq);
    let new_remote = g.can_create_remote();
    g.corp
        .hand
        .iter()
        .filter(move |_| hand)
        .chain(g.corp.discard.iter().filter(move |_| discard))
        .filter(move |p| {
            if source == InstallFrom::FreeIceFromHq && p.id.card().kind != Kind::Ice {
                return false;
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
            Target::RemoveHeap => {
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
                    .filter(|p| r.trash.is_some_and(|rule| rule.target.accepts(p.id.card())))
                    .map(|p| Action::Select(p.uid)),
            );
            if r.trash.is_some_and(|rule| {
                matches!(
                    rule.alternative,
                    TrashChoice::SelectOrEnd | TrashChoice::PayOrEnd { .. }
                )
            }) {
                out.push(Action::Encounter(Choice::EndRun));
            }
        }
        Window::Install => {
            out.extend(installable(g, r.install_source).map(|p| Action::Select(p.uid)));
            if r.install_source != InstallFrom::Archives {
                out.push(Action::Encounter(Choice::Decline));
            }
        }
        Window::InstallAt => {
            if let Some(p) = r.installing.and_then(|uid| g.piece(uid)) {
                if r.install_source == InstallFrom::FreeFromHqOrArchives {
                    out.extend(
                        g.install_destinations(p)
                            .map(|(server, _)| Action::Install {
                                uid: p.uid,
                                server: Some(server.to_owned()),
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
        Target::RemoveHeap => g.runner.discard.is_empty(),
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
        (TrashProgram | SelectTrash, Encounter(Choice::EndRun)) => finish(g)?,
        (TrashProgram, Encounter(Choice::Mill(n))) => {
            let r = current(g)?;
            r.trash = None;
            let source = r.focus.ok_or("Missing mill source")?;
            continue_firing(g)?;
            g.effects(Side::Runner, source, &[Effect::TrashStack(n)])?;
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
            r.trash_limit_reached |= rule.once;
            continue_firing(g)?;
            after_trash(g, source, rule)?;
            if matches!(rule.alternative, TrashChoice::PayOrEnd { .. }) {
                g.trash_as_cost(uid)?;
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
                Target::Advance => g.piece_mut(uid).ok_or("Missing target")?.advancement += 1,
                Target::TrashGrip => g.trash_by(Side::Runner, uid)?,
                Target::RemoveHeap => {
                    let p = g.take(uid)?;
                    g.runner.removed.push(p);
                }
                Target::TopFromHq | Target::ReturnToDeck | Target::ShuffleIntoDeck => {
                    let mut p = g.take(uid)?;
                    p.faceup = false;
                    g.rotate(&mut p);
                    g.corp.deck.insert(0, p);
                    if pick == Target::ShuffleIntoDeck {
                        g.shuffle(Side::Corp);
                    }
                }
            }
        }
        (Install, Encounter(Choice::Decline)) => continue_firing(g)?,
        (Install, Action::Select(uid)) => {
            let r = current(g)?;
            if r.install_source == InstallFrom::FreeIceFromHq {
                let server = r.server.clone();
                continue_firing(g)?;
                g.install_corp(uid, server, 0)?;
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
            continue_firing(g)?;
            if let Choice::InstallIce(uid) = choice {
                let r = active(g)?;
                let server = r.server.clone();
                g.install_inward(uid, &server, r.position - 1)?;
            }
        }

        _ => return Err("Invalid encounter selection"),
    }
    Ok(())
}

pub(super) fn trash_all(g: &mut Game, target: TrashTarget) -> Result<()> {
    let targets: Vec<_> = g
        .rig
        .iter()
        .filter(|p| target.accepts(p.id.card()))
        .map(|p| p.uid)
        .collect();
    for uid in targets {
        if g.rig.iter().any(|p| p.uid == uid) {
            g.trash_by(Side::Corp, uid)?;
        }
    }
    Ok(())
}

pub(super) fn trash(g: &mut Game, uid: Uid, rule: Trash) -> Result<()> {
    if rule.once && active(g)?.trash_limit_reached {
        return Ok(());
    }
    let eligible = g.rig.iter().any(|p| rule.target.accepts(p.id.card()));
    if !eligible {
        match rule.alternative {
            TrashChoice::EndOrTrash | TrashChoice::PayOrEnd { .. } => return finish(g),
            TrashChoice::Mill(n) => return g.effects(Side::Runner, uid, &[Effect::TrashStack(n)]),
            TrashChoice::None | TrashChoice::ThenEnd => return after_trash(g, uid, rule),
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

pub(super) fn install(g: &mut Game, uid: Uid, source: InstallFrom) -> Result<()> {
    if installable(g, source).next().is_none() {
        return Ok(());
    }
    let r = current(g)?;
    r.install_source = source;
    r.open(Window::Install);
    r.focus = Some(uid);
    g.side = Side::Corp;
    Ok(())
}

pub(super) fn inward(g: &mut Game, uid: Uid) -> Result<()> {
    let mut choices = g
        .corp
        .hand
        .iter()
        .chain(&g.corp.discard)
        .filter(|p| p.id.card().kind == Kind::Ice)
        .map(|p| Choice::InstallIce(p.uid))
        .collect::<Vec<_>>();
    if !choices.is_empty() {
        choices.push(Choice::Decline);
        current(g)?.ask(Window::InwardInstall, uid, choices);
        g.side = Side::Corp;
    }
    Ok(())
}
