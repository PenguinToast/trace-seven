//! Compare choices made before a reveal against the same set of future
//! defenses. Each possible layout has probability mass once, irrespective
//! of the number of affordable answers available to the Corp.
use super::*;
use crate::runner::setup::run_boost;
use horizon::layers::{assignments, defense};
use trace7_rules::cards::{Event, effects};

struct Commitment {
    tool: Seen,
    choice: Option<usize>,
}

impl Seat<'_> {
    pub(in crate::runner) fn entry_damage(&self, site: &Server) -> i64 {
        if self.view.run.is_some() {
            return 0;
        }
        site.root
            .iter()
            .filter(|p| p.rezzed && !p.suppressed)
            .filter_map(|p| p.id)
            .flat_map(|id| effects(id, Event::RunStarted))
            .filter_map(|fx| match fx {
                Effect::Damage(_, n) => Some(i64::from(n)),
                _ => None,
            })
            .sum()
    }

    fn commitments(&self, setup: preparation::Step<'_>, live: Option<i64>) -> Vec<Commitment> {
        let installed = || self.rig().filter(|p| !p.suppressed);
        if let Some((face, classes)) = setup.install.into_iter().chain(installed()).find_map(|p| {
            let id = p.id?;
            if p.declared.is_some() {
                return None;
            }
            effects(id, Event::Installed).find_map(|fx| match fx {
                Effect::Runner(RunnerEffect::DeclareClass(classes)) => Some((p, classes)),
                _ => None,
            })
        }) {
            return classes
                .into_iter()
                .map(|class| Commitment {
                    tool: Seen {
                        declared: Some(class),
                        ..face.clone()
                    },
                    choice: None,
                })
                .collect();
        }
        let Some(boost) = live.or_else(|| {
            self.view
                .run
                .is_none()
                .then(|| installed().find_map(|p| run_boost(p.id?)))
                .flatten()
        }) else {
            return vec![];
        };
        installed()
            .chain(setup.install)
            .filter_map(|p| {
                let id = p.id?;
                if !id.card().has_subtype("icebreaker") {
                    return None;
                }
                let strength = p.strength.or_else(|| id.card().strength.map(i64::from))?;
                let choice = self
                    .view
                    .offers
                    .iter()
                    .position(|a| a.card.as_deref() == Some(&p.uid));
                if live.is_some() && choice.is_none() {
                    return None;
                }
                Some(Commitment {
                    tool: Seen {
                        strength: Some(strength + boost),
                        ..p.clone()
                    },
                    choice,
                })
            })
            .collect()
    }

    /// A public opening trigger can strengthen one chosen breaker for
    /// the entire run. Offer the same commitments to Corp forecasts.
    pub(crate) fn opening_tools(&self) -> Vec<Seen> {
        self.commitments(Default::default(), None)
            .into_iter()
            .map(|c| c.tool)
            .collect()
    }

    pub(in crate::runner) fn choose_boost(&self) -> Option<usize> {
        let run = self.view.run.as_ref()?;
        let amount = run_boost(self.view.focus.as_ref()?.id?)?;
        let site = self.server(&run.server);
        let attack = Attack {
            value: 0,
            budget: self.credits + run.credits,
            grip: self.hand.len() as i64,
            tax: 0,
            entry: routes::Entry {
                cash: self.credits,
                clicks: self.clicks,
                event: run.source,
                setup: Default::default(),
                pending_install: false,
            },
        };
        let (_, _, choice) = self.quote_paths(site, attack, 8, Some(amount), |path| {
            1. + path.credits as f64 / 100.
        })?;
        choice
    }

    pub(super) fn quote_paths(
        &self,
        site: &Server,
        attack: Attack<'_>,
        limit: usize,
        live: Option<i64>,
        offer: impl Fn(&Approach) -> f64,
    ) -> Option<(f64, f64, Option<usize>)> {
        let mut hidden = assignments(site, &self.available_guards(), limit);
        if hidden.is_empty() {
            return None;
        }
        // Cost and availability come from the original slot. A reply
        // that takes it has a live encounter, including its counter costs.
        for (guards, _) in &mut hidden {
            for guard in guards {
                guard.rezzed = true;
            }
        }
        let known = defense::remembered(site);
        let worlds = defense::worlds(site, &hidden, &known, self.opening_bank(), attack.tax);
        let choices = self.commitments(attack.entry.setup, live);
        choices
            .iter()
            .map(Some)
            .chain(choices.is_empty().then_some(None))
            .map(|choice| {
                let mut entry = attack.entry;
                if let Some(c) = choice {
                    entry.setup.install = Some(&c.tool);
                }
                // Different hidden layouts can leave exactly the same active
                // ice, e.g. when several possible rezzes are unaffordable.
                // Reuse the quote for this commitment only. Keep every
                // layout and its original probability in the sum.
                let mut quoted = Vec::new();
                let mut chance = 0.;
                let mut value = 0.;
                'world: for world in &worlds {
                    let mut worst = f64::INFINITY;
                    for reply in &world.replies {
                        let score = if let Some((_, score)) =
                            quoted.iter().find(|(guards, _)| *guards == reply)
                        {
                            *score
                        } else {
                            let score = self
                                .approach_cost(
                                    &site.id,
                                    reply.iter().copied().rev(),
                                    attack.budget,
                                    attack.grip,
                                    attack.tax,
                                    Some(entry),
                                )
                                .filter(|p| !p.pending_install)
                                .map(|mut path| {
                                    // Money paid to reveal a layer cannot
                                    // also fund a hidden upgrade at arrival.
                                    let paid = reply
                                        .iter()
                                        .filter(|p| {
                                            site.ice.iter().any(|q| q.uid == p.uid && !q.rezzed)
                                        })
                                        .map(|p| (defense::fee(p) + attack.tax).max(0))
                                        .sum::<i64>();
                                    path.corp_credits = (path.corp_credits - paid).max(0);
                                    offer(&path)
                                });
                            if worlds.len() > 1 {
                                quoted.push((reply, score));
                            }
                            score
                        };
                        let Some(score) = score else { continue 'world };
                        worst = worst.min(score);
                    }
                    chance += world.chance;
                    value += world.chance * worst;
                }
                (chance, value, choice.and_then(|c| c.choice))
            })
            .max_by(|a, b| a.1.total_cmp(&b.1).then_with(|| a.0.total_cmp(&b.0)))
    }
}
