use super::*;
use Stage::*;
use cards::ice::Subroutine;

/// Avoid using an agenda with active stolen text as a fixed block of
/// starting points. Such cards can change the race before either player acts.
fn active_when_stolen(p: PrintId) -> bool {
    definition(p)
        .and_then(|d| d.scoring)
        .is_some_and(|s| s.score_effect == Some(Side::Runner) || (s.active)(Side::Runner, 1))
}

/// Bounded subset sums in draw order. Each physical copy can contribute
/// once. A failed search leaves the candidate pool unchanged.
fn scored(pool: &mut Vec<PrintId>, needed: i16) -> Option<Vec<PrintId>> {
    let mut possible = vec![(0, Vec::new())];
    for &p in pool.iter() {
        if active_when_stolen(p) {
            continue;
        }
        for i in 0..possible.len() {
            let points = possible[i].0 + p.card().points?;
            if points >= 7 || possible.iter().any(|(total, _)| *total == points) {
                continue;
            }
            let mut selected = possible[i].1.clone();
            selected.push(p);
            if points >= needed {
                for &id in &selected {
                    take(pool, |q| q == id).expect("selected physical agenda");
                }
                return Some(selected);
            }
            possible.push((points, selected));
        }
    }
    None
}

fn take(cards: &mut Vec<PrintId>, accept: impl Fn(PrintId) -> bool) -> Option<PrintId> {
    let i = cards.iter().copied().position(accept)?;
    Some(cards.remove(i))
}

fn prize(id: PrintId, stage: Stage, equipment: bool) -> bool {
    let Some(cost) = id.card().advancement.filter(|&x| x > 0) else {
        return false;
    };
    if active_when_stolen(id)
        || definition(id).is_some_and(|d| {
            d.modifiers.iter().any(|m| {
                matches!(
                    m,
                    Modifier::InstallFaceup | Modifier::CannotScoreOnInstallTurn
                )
            }) || d.scoring.is_some_and(|s| s.cost_restriction.is_some())
                || d.requirement.is_some()
                || d.steal_fee > 0
                || d.steal_clicks > 0
                || d.steal_net > 0
                || d.steal_trash.is_some()
                || d.steal_shuffle.is_some()
                || equipment
                    && d.triggers
                        .iter()
                        .any(|trigger| trigger.on == cards::Event::Stolen)
        })
    {
        return false;
    }
    if equipment && (cost < 2 || id.card().points.unwrap_or_default() == 0) {
        return false;
    }
    match stage {
        Install => cost == 2,
        Race => (3..=5).contains(&cost),
        _ => true,
    }
}

fn cheap_stop(p: PrintId) -> bool {
    p.card().kind == Kind::Ice
        && p.card().cost.is_some_and(|n| n <= 5)
        && definition(p).and_then(|d| d.ice).is_some_and(|ice| {
            // Counter-based printed text can grant the stop on rez.
            ice.subs
                .iter()
                .chain(ice.extra.as_ref().map(|rows| &rows.instruction))
                .any(|s| matches!(s, Subroutine::EndRun))
        })
}

fn front(deck: &mut Vec<PrintId>, n: usize) -> Vec<PrintId> {
    deck.drain(..n.min(deck.len())).collect()
}

impl Sampler {
    /// A single unconditional end-the-run subroutine, no mandatory
    /// encounter cost and enough money to break after the install.
    pub(super) fn gear(&mut self, [corp, runner]: Pair) -> Option<Gear> {
        let mut options = Vec::new();
        for (ice, tools) in [
            ("palisade", &["marjanah", "cleaver", "makler"][..]),
            ("ping", &["marjanah", "cleaver", "makler"][..]),
            ("flyswatter", &["buzzsaw", "cats_cradle"][..]),
        ] {
            let guard = id(ice).expect("diagnostic guard");
            if corp.contains(guard) {
                for name in tools {
                    let breaker = id(name).expect("diagnostic breaker");
                    if runner.contains(breaker) {
                        options.push(Gear { guard, breaker });
                    }
                }
            }
        }
        self.shuffle(&mut options);
        options.into_iter().next()
    }

    pub(super) fn position(
        &mut self,
        [corp, runner]: Pair,
        stage: Stage,
        gear: Option<Gear>,
        dry: bool,
    ) -> Option<Position> {
        let in_hand = matches!(stage, Install | Race);
        let mut all = corp.deck().copies;
        self.shuffle(&mut all);
        let (mut agendas, mut stock): (Vec<_>, Vec<_>) =
            all.into_iter().partition(|p| p.card().kind == Kind::Agenda);
        let target = take(&mut agendas, |p| prize(p, stage, gear.is_some()))?;
        let need = 7 - target.card().points?;
        let corp_score = scored(&mut agendas, need)?;
        let runner_score = scored(&mut agendas, need)?;

        let guard = if let Some(e) = gear {
            Some(take(&mut stock, |p| p == e.guard)?)
        } else if matches!(stage, Defend | Race) {
            take(&mut stock, cheap_stop)
        } else {
            None
        };
        if stage == Defend && guard.is_none() {
            return None;
        }
        let gap = match stage {
            Score => 0,
            Build => 2,
            _ => 1,
        };
        let advancement = target.card().advancement? - gap;
        let clicks = match stage {
            Economy | Build => 2,
            Install | Race => 3,
            _ => 1,
        };
        let credits = if stage == Economy {
            0
        } else {
            guard.and_then(|g| g.card().cost).unwrap_or_default() + 2 + self.draw(4) as i16
        };
        let mut servers = Vec::new();
        if !in_hand || guard.is_some() {
            servers.push(Server {
                id: "remote1".into(),
                root: (!in_hand)
                    .then_some(Installed {
                        id: target,
                        rezzed: false,
                        advancement,
                    })
                    .into_iter()
                    .collect(),
                ice: guard
                    .into_iter()
                    .map(|id| Installed {
                        id,
                        rezzed: false,
                        advancement: 0,
                    })
                    .collect(),
            });
        }

        // Never make Archives the obvious winning access. In dry deals keep
        // spare agendas below the first five R&D accesses as well.
        let mut hq: Vec<_> = in_hand.then_some(target).into_iter().collect();
        if !dry && !agendas.is_empty() && self.draw(2) != 0 {
            hq.push(agendas.pop()?);
        }
        hq.extend(front(&mut stock, 1 + self.draw(3)));
        let mut rd = agendas;
        rd.extend(front(
            &mut stock,
            if stage == Race { 4 } else { 1 } + self.draw(3),
        ));
        self.shuffle(&mut rd);
        if dry {
            if stock.len() < 5 {
                return None;
            }
            rd.splice(..0, front(&mut stock, 5));
        }
        let mut stack = runner.deck().copies;
        self.shuffle(&mut stack);
        if let Some(e) = gear {
            take(&mut stack, |p| p == e.breaker)?;
        }
        let mut grip = front(
            &mut stack,
            2 + self.draw(if gear.is_some() { 3 } else { 4 }),
        );
        if let Some(e) = gear {
            grip.insert(self.draw(grip.len() + 1), e.breaker);
        }

        self.shuffle(&mut hq);
        let corp = Piles {
            credits,
            hand: hq,
            scored: corp_score,
            deck: rd,
            discard: stock.into_iter().map(|p| (p, self.draw(3) != 0)).collect(),
        };
        let runner = Piles {
            credits: 1 + self.draw(6) as i16,
            hand: grip,
            scored: runner_score,
            deck: front(&mut stack, 4 + self.draw(8)),
            discard: stack.into_iter().map(|p| (p, true)).collect(),
        };
        Some(Position {
            active: if matches!(stage, Steal | Defend) {
                Side::Runner
            } else {
                Side::Corp
            },
            turn: 15 + self.draw(8) as u32,
            clicks,
            corp,
            runner,
            rig: Vec::new(),
            servers,
        })
    }
}
