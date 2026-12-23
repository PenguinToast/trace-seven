//! Delayed training labels. Only the executor knows physical copies. No
//! outcomes can be read until the game ends, including during a pending run.
use trace7_rules::{Action, Game, Kind, Occurrence, Side, Uid};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AgendaOutcome {
    pub prompt: usize,
    pub scored: bool,
    pub stolen: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AttackOutcome {
    pub prompt: usize,
    pub accessed: bool,
    pub stole: bool,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Outcomes {
    pub corp: Vec<AgendaOutcome>,
    pub runner: Vec<AttackOutcome>,
}

struct Candidate {
    uid: Uid,
    turn: u32,
    outcome: AgendaOutcome,
}

struct Declaration {
    turn: u32,
    server: String,
    prompt: usize,
}

#[derive(Default)]
pub struct Milestones {
    turn: Option<(u32, Side)>,
    corp_prompts: usize,
    runner_prompts: usize,
    agendas: Vec<Candidate>,
    starting: Option<Declaration>,
    active: Option<AttackOutcome>,
    attacks: Vec<AttackOutcome>,
}

impl Milestones {
    /// Call once after inference for an accepted choice. Forced choices
    /// advance the actor's prompt clock but cannot earn voluntary labels.
    pub fn selected(&mut self, game: &Game, action: &Action, voluntary: bool) {
        self.turn = Some((game.turn, game.active));
        if game.side == Side::Runner {
            let prompt = self.runner_prompts;
            self.runner_prompts += 1;
            if game.run.is_none() && game.phase_name() == "action" {
                self.starting = match action {
                    Action::Run(server) if voluntary => Some(Declaration {
                        prompt,
                        server: server.clone(),
                        turn: game.turn,
                    }),
                    _ => None,
                };
            }
            return;
        }
        let prompt = self.corp_prompts;
        self.corp_prompts += 1;
        if !voluntary {
            return;
        }
        // Installing an agenda and playing an operation are distinct
        // native actions. Only the former can lead to a scored copy.
        if let Action::Install { uid, .. } | Action::Advance(uid) = *action
            && game
                .piece(uid)
                .is_some_and(|p| p.id.card().kind == Kind::Agenda)
        {
            self.agendas.push(Candidate {
                uid,
                turn: game.turn,
                outcome: AgendaOutcome {
                    prompt,
                    scored: false,
                    stolen: false,
                },
            });
        }
    }

    /// Consume one freshly recorded action, including all of its automatic
    /// effects. A run can both start and end without another decision.
    pub fn resolved(&mut self, game: &Game) {
        // An automatic turn boundary can share a resolution with a
        // scoring effect. Use the turn at the score, before that boundary.
        let (mut turn, mut active) = self.turn.unwrap_or((game.turn, game.active));
        for entry in &game.activity().events {
            match &entry.fact {
                Occurrence::Turn { side, turn: next } => {
                    turn = *next;
                    active = *side;
                }
                Occurrence::RunStarted { server, .. } => {
                    if let Some(attempt) = self.starting.take()
                        && attempt.turn == turn
                        && attempt.server == *server
                        && entry.origin.cause.source().is_none()
                    {
                        self.active = Some(AttackOutcome {
                            prompt: attempt.prompt,
                            accessed: false,
                            stole: false,
                        });
                    }
                }
                Occurrence::RunEnded { .. } => {
                    if let Some(done) = self.active.take() {
                        self.attacks.push(done);
                    }
                }
                Occurrence::Accessed { .. } => {
                    if let Some(run) = &mut self.active {
                        run.accessed = true;
                    }
                }
                Occurrence::Scored { card, side, .. } => {
                    if *side == Side::Runner
                        && let Some(run) = &mut self.active
                    {
                        run.stole = true;
                    }
                    // Include the intervening Runner turn and the following
                    // Corp turn. An older attempt on this copy gets no credit.
                    for candidate in self.agendas.iter_mut().rev() {
                        let age = turn.saturating_sub(candidate.turn);
                        if age > 1 || age == 1 && active == Side::Runner {
                            break;
                        }
                        if candidate.uid == card.uid {
                            match side {
                                Side::Corp => candidate.outcome.scored = true,
                                Side::Runner => candidate.outcome.stolen = true,
                            }
                        }
                    }
                }
                _ => {}
            }
        }
        self.turn = Some((turn, active));
    }

    pub fn outcomes(&self, game: &Game) -> Option<Outcomes> {
        game.is_finished().then(|| Outcomes {
            corp: self.agendas.iter().map(|c| c.outcome).collect(),
            runner: self.attacks.iter().chain(&self.active).copied().collect(),
        })
    }
}

#[cfg(test)]
mod tests;
