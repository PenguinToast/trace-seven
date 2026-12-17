//! Runner abilities spanning an installation, start or end of a turn.
use super::*;
#[cfg(test)]
mod tests;

#[derive(Clone, Copy, Debug)]
pub(super) enum Choice {
    Search(usize, Option<usize>),
    Take(usize),
    Trojan(usize),
    Viruses(usize),
    Spend(usize, u8),
    Prevent(usize),
    Score(usize),
    Reward(usize),
    Sabotage(usize),
    Alarm(usize),
    Preview(usize),
    Whistle(usize),
    Name(usize),
}

fn trojan(p: &Installed) -> bool {
    programs::matches(p.id, "trojan") && !programs::matches(p.id, "virus")
}

fn targets(g: &Game, prior: Option<usize>) -> impl Iterator<Item = (usize, CardId)> + '_ {
    let prior = prior.map(|i| g.deal.runner.deck[i]);
    g.deal
        .runner
        .deck
        .iter()
        .copied()
        .enumerate()
        .filter(move |&(_, id)| {
            prior != Some(id) && (programs::matches(id, "weapon") || programs::matches(id, "virus"))
        })
}

// Keep choices private until both picks are made. Deck indices identify
// physical copies locally, never their order in the returned action menu.
pub(super) fn search(g: &mut Game, i: usize, first: Option<usize>) {
    if targets(g, first).next().is_some() {
        Choice::Search(i, first).ask(g);
    } else {
        host(g, i, first, None);
    }
}

fn host(g: &mut Game, i: usize, first: Option<usize>, second: Option<usize>) {
    let deck = &mut g.deal.runner.deck;
    if let Some(j) = first {
        g.rig.pieces[i].extra_hosts.push(deck.remove(j));
        if let Some(k) = second {
            g.rig.pieces[i]
                .extra_hosts
                .push(deck.remove(k - usize::from(k > j)));
        }
    }
    crate::effects::shuffle_stack(g);
}

pub(super) fn preview(g: &mut Game, i: usize) {
    if !g.deal.runner.deck.is_empty() {
        Choice::Preview(i).ask(g)
    }
}

pub(crate) fn action_end(g: &mut Game) -> Result<bool, &'static str> {
    for (i, p) in g.rig.pieces.iter().enumerate() {
        if muted(g, i) {
            continue;
        }
        if card(p.id).id == "underdome_irregulars"
            || (card(p.id).id == "cacophony" && p.power.unwrap_or(0) >= 2)
        {
            g.rig.triggers.push(Trigger::Installed(i));
        }
    }
    if g.rig.triggers.is_empty() {
        return Ok(false);
    }
    g.rig.ending_action = true;
    g.phase = Phase::Trigger;
    resume_triggers(g)?;
    Ok(true)
}

pub(crate) fn resume_alarm(g: &mut Game) -> Result<(), &'static str> {
    if g.run.is_none()
        && g.phase == Phase::Response
        && let Some(pending) = g.rig.alarm_pending.take()
    {
        g.rig.triggers = pending;
        g.phase = Phase::Trigger;
        g.side = Side::Runner;
        resume_triggers(g)?;
    }
    Ok(())
}

pub(super) fn trigger(g: &mut Game, i: usize) -> Result<(), &'static str> {
    match card(g.rig.pieces[i].id).id.as_str() {
        "alarm_clock"
            if crate::servers::roots::can_run(g, "hq")
                && crate::identity::run_cost(g, "hq") <= g.credits[1]
                && crate::servers::roots::run_clicks(g, "hq") <= g.clicks[1] =>
        {
            Choice::Alarm(i).ask(g)
        }
        "whistleblower" => Choice::Whistle(i).ask(g),
        "the_nihilist"
            if g.rig
                .pieces
                .iter()
                .map(|p| p.virus.unwrap_or(0))
                .sum::<u16>()
                >= 2 =>
        {
            Choice::Viruses(i).ask(g)
        }
        "asmund_pudlat" if !g.rig.pieces[i].extra_hosts.is_empty() => Choice::Take(i).ask(g),
        "asmund_pudlat" => trash_source(g, i),
        "urban_art_vernissage" if g.rig.pieces.iter().any(trojan) => Choice::Trojan(i).ask(g),
        "jeitinho" => Choice::Score(i).ask(g),
        "underdome_irregulars" if g.rig.ice_rez == Some(g.serial) => Choice::Reward(i).ask(g),
        "underdome_irregulars" => trash_source(g, i),
        "cacophony" => Choice::Sabotage(i).ask(g),
        _ => {}
    }
    Ok(())
}

impl Choice {
    pub(super) fn phase(self) -> &'static str {
        match self {
            Self::Whistle(_) | Self::Name(_) => "success",
            Self::Preview(_) => "initiation",
            _ => "response",
        }
    }
    fn ask(self, g: &mut Game) {
        g.rig.upkeep_choice = Some(self);
        g.side = if matches!(self, Self::Prevent(_)) {
            Side::Corp
        } else {
            Side::Runner
        };
        g.phase = Phase::RigChoice;
    }
    pub(super) fn slot(self) -> Option<usize> {
        match self {
            Self::Preview(i)
            | Self::Alarm(i)
            | Self::Whistle(i)
            | Self::Name(i)
            | Self::Score(i)
            | Self::Viruses(i)
            | Self::Prevent(i)
            | Self::Trojan(i)
            | Self::Reward(i)
            | Self::Sabotage(i) => Some(i),
            _ => None,
        }
    }

    pub(super) fn options(self, g: &Game, out: &mut Vec<Action>) {
        match self {
            Self::Name(_) => {
                for id in 1..=crate::catalog::count() as CardId {
                    if card(id).kind == Kind::Agenda {
                        out.push(Action {
                            kind: "choice",
                            id: Some(id),
                            ..Default::default()
                        });
                    }
                }
            }
            Self::Alarm(_) => out.extend([true, false].map(|b| Action {
                kind: "choice",
                answer: Some(b),
                purpose: Some("run"),
                ..Default::default()
            })),
            Self::Search(_, prior) => {
                for (j, id) in targets(g, prior) {
                    out.push(Action {
                        kind: "select",
                        id: Some(id),
                        stack_slot: Some(j),
                        purpose: Some("host"),
                        ..Default::default()
                    });
                }
                out.sort_by_key(|a| a.id);
                out.push(Action {
                    purpose: Some("host"),
                    ..decline()
                });
            }
            Self::Take(i) => {
                for (j, &id) in g.rig.pieces[i].extra_hosts.iter().enumerate() {
                    out.push(Action {
                        kind: "select",
                        id: Some(id),
                        rig: Some(i),
                        rig_hosted: Some(j),
                        ..Default::default()
                    });
                }
                out.push(Action {
                    purpose: None,
                    ..decline()
                });
            }
            Self::Trojan(_) | Self::Spend(..) => {
                let return_card = matches!(self, Self::Trojan(_));
                for (j, p) in g.rig.pieces.iter().enumerate() {
                    if if return_card {
                        trojan(p)
                    } else {
                        p.virus.unwrap_or(0) > 0
                    } {
                        out.push(Action {
                            purpose: return_card.then_some("recover"),
                            ..select(j, p)
                        });
                    }
                }
                if return_card {
                    out.push(Action {
                        purpose: Some("recover"),
                        ..decline()
                    });
                }
            }
            Self::Reward(_) => out.extend([true, false].map(|b| Action {
                kind: "choice",
                first_option: Some(b),
                ..Default::default()
            })),
            _ => out.extend([true, false].map(|b| Action {
                kind: "choice",
                answer: Some(b),
                ..Default::default()
            })),
        }
    }

    pub(super) fn resolve(self, g: &mut Game, a: Action) -> Result<(), &'static str> {
        let yes = a.answer == Some(true);
        g.side = Side::Runner;
        if matches!(self, Self::Preview(_)) {
            if yes {
                g.rig.inspected = [
                    g.deal.runner.deck.first().copied(),
                    g.deal.runner.deck.get(1).copied(),
                ];
            }
            g.phase = Phase::Initiation;
            return Ok(());
        }
        g.phase = Phase::Trigger;
        match self {
            Self::Alarm(i) if yes => {
                g.rig.alarm_pending = Some(std::mem::take(&mut g.rig.triggers));
                g.rig.run_source = Some(i);
                g.passed = false;
                return crate::run::accepted_toll(g, "hq");
            }
            Self::Whistle(i) if yes => Self::Name(i).ask(g),
            Self::Name(i) => {
                let id = a.id.ok_or("Missing agenda name")?;
                g.run
                    .as_mut()
                    .ok_or("Missing Whistleblower run")?
                    .free_agendas
                    .push(id);
                trash_source(g, i);
            }
            Self::Search(i, first) => {
                if first.is_none() && a.stack_slot.is_some() {
                    search(g, i, a.stack_slot);
                    if g.rig.upkeep_choice.is_some() {
                        return Ok(());
                    }
                } else {
                    host(g, i, first.or(a.stack_slot), first.and(a.stack_slot))
                }
                return nested::resume(g, false);
            }
            Self::Take(i) => {
                if let Some(j) = a.rig_hosted {
                    g.deal
                        .runner
                        .hand
                        .push(g.rig.pieces[i].extra_hosts.remove(j));
                    if g.rig.pieces[i].extra_hosts.is_empty() {
                        trash_source(g, i);
                    }
                }
            }
            Self::Trojan(i) => {
                if let Some(j) = a.rig {
                    let id = remove_source(g, j);
                    g.deal.runner.hand.push(id);
                    let p = &mut g.rig.pieces[i - usize::from(j < i)];
                    p.credit += 2;
                    p.used = Some(g.serial);
                }
            }
            Self::Viruses(i) if yes => Self::Spend(i, 2).ask(g),
            Self::Spend(i, n) => {
                *g.rig.pieces[a.rig.ok_or("Missing virus source")?]
                    .virus
                    .as_mut()
                    .ok_or("Missing virus")? -= 1;
                if n > 1 {
                    Self::Spend(i, n - 1).ask(g)
                } else if !g.deal.corp.deck.is_empty() {
                    Self::Prevent(i).ask(g)
                } else {
                    g.deal.draw(false, 2)?;
                }
            }
            Self::Prevent(_) if yes => {
                let id = g.deal.corp.deck.remove(0);
                g.archive(id, false);
                // The Corp chooses, but the trash instruction is still
                // resolving from the Runner's copy of The Nihilist.
                crate::identity::runner_trash(g)?;
            }
            Self::Prevent(_) => {
                g.deal.draw(false, 2)?;
            }
            Self::Score(i) if yes => {
                let id = remove_source(g, i);
                g.scored[RUNNER].push(id);
                if g.scored[RUNNER]
                    .iter()
                    .filter(|&&n| card(n).id == "jeitinho" || programs::matches(n, "assassination"))
                    .count()
                    >= 3
                {
                    g.phase = Phase::Finished;
                    g.winner = Some(Side::Runner);
                    g.reason = Some("jeitinho");
                    return Ok(());
                }
            }
            Self::Reward(_) if a.first_option == Some(true) => {
                g.deal.draw(false, 2)?;
            }
            Self::Reward(_) if g.tags > 0 => {
                g.tags -= 1;
                return untag::resolve(g, untag::Resume::Trigger);
            }
            Self::Sabotage(i) if yes => {
                *g.rig.pieces[i].power.as_mut().unwrap() -= 2;
                challenge::Sabotage::Cacophony.begin(g);
            }
            _ => {}
        }
        if g.phase == Phase::RigChoice {
            return Ok(());
        }
        resume_triggers(g)
    }
}
