//! Short damage lines. The first step is always authorized by the
//! current menu. No plan is persisted across an intervening decision.
//! A follow-up may become affordable or tagged later in the same line.
use super::*;

const MAX_STEPS: usize = 9;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Play {
    Operation(PrintId),
    Ability(PrintId),
    Install(PrintId),
    Advance,
    Score(PrintId),
    Credit,
}

pub(crate) struct Forecast {
    pub(crate) first: usize,
    #[cfg(test)]
    pub(crate) sequence: Vec<Play>,
}

struct Move {
    action: Option<usize>,
    play: Play,
    price: i64,
    clicks: i64,
    uses: i64,
    effect: Step,
}

#[derive(Clone, Copy)]
enum Step {
    Attack,
    Income(i64),
    ExtraClicks(i64),
    Tags(i64),
    Install,
    Advance,
    Score,
    Place(i64),
}

#[derive(Clone, Copy)]
struct State {
    race: Race,
    installed: bool,
    need: i64,
    won: bool,
}

struct Search<'a, 'v> {
    seat: &'a Seat<'v>,
    moves: Vec<Move>,
    visits: u16,
    #[cfg(test)]
    path: Vec<Play>,
}
impl Search<'_, '_> {
    fn step(&self, m: &Move, mut state: State) -> Option<State> {
        let race = &mut state.race;
        if m.clicks > race.clicks || m.price > race.funds {
            return None;
        }
        race.clicks -= m.clicks;
        race.funds -= m.price;
        match m.effect {
            Step::Income(n) => race.funds += n,
            Step::ExtraClicks(n) => race.clicks += n,
            Step::Tags(n) => race.physical_tags += n,
            Step::Install if !state.installed => state.installed = true,
            Step::Advance if state.installed && state.need > 0 => state.need -= 1,
            Step::Place(count) if state.installed && state.need > 0 => state.need -= count,
            Step::Score if state.installed && state.need <= 0 => {
                let Play::Score(id) = m.play else {
                    return None;
                };
                let d = definition(id)?;
                if near_win(
                    &self.seat.view.corp,
                    i64::from(id.card().points.unwrap_or_default()),
                ) {
                    state.won = true;
                    return Some(state);
                }
                let mut hit = Strike::default();
                for e in effects(id, Event::Scored) {
                    hit.effect(e);
                }
                for h in d.ai {
                    match *h {
                        Hint::TemporaryScoreTags(n) => hit.tags += i64::from(n),
                        Hint::ScoreDamageIfTagged(n)
                            if self.seat.view.runner.tagged_with(race.physical_tags) =>
                        {
                            hit.damage += i64::from(n);
                            hit.meat += i64::from(n);
                        }
                        Hint::ScoreDamageIfTagged(_) => hit.tags += 1,
                        _ => (),
                    }
                }
                if let Some(identity) = self.seat.view.corp.active_identity {
                    for e in effects(identity, Event::Scored) {
                        hit.effect(e);
                    }
                }
                race.apply(hit);
            }
            Step::Attack => {
                let Play::Operation(id) = m.play else {
                    return None;
                };
                let d = definition(id)?;
                if !self
                    .seat
                    .conditions(d, race.physical_tags, m.action.is_some())
                {
                    return None;
                }
                let p = Seen {
                    id: Some(id),
                    ..Default::default()
                };
                let hit = self.seat.shot(&p, d, race.physical_tags);
                if !hit.matters() || hit.bid > race.funds {
                    return None;
                }
                race.apply(hit);
            }
            _ => return None,
        }
        (race.funds >= 0 && race.physical_tags >= 0).then_some(state)
    }

    fn visit(&mut self, state: State, first: Option<usize>, depth: usize) -> Option<Forecast> {
        if state.won || state.race.grip < 0 {
            return Some(Forecast {
                first: first?,
                #[cfg(test)]
                sequence: self.path.clone(),
            });
        }
        if depth >= MAX_STEPS || self.visits == 0 {
            return None;
        }
        self.visits -= 1;
        for i in 0..self.moves.len() {
            let m = &self.moves[i];
            if m.uses == 0 || (first.is_none() && m.action.is_none()) {
                continue;
            }
            let Some(next) = self.step(m, state) else {
                continue;
            };
            let initial = first.or(m.action);
            #[cfg(test)]
            self.path.push(m.play);
            self.moves[i].uses -= 1;
            let line = self.visit(next, initial, depth + 1);
            self.moves[i].uses += 1;
            #[cfg(test)]
            self.path.pop();
            if line.is_some() {
                return line;
            }
        }
        None
    }

    fn score_moves(
        &mut self,
        p: &Seen,
        installed: bool,
        race: Race,
        projecting: bool,
    ) -> Option<State> {
        let id = p.id?;
        let d = definition(id)?;
        if !agenda(p)
            || p.cannot_score
            || d.scoring.is_some_and(|s| s.cost_restriction.is_some())
            || !installed && self.seat.blocks_same_turn_score(p)
        {
            return None;
        }
        let matters = d.ai.iter().any(|h| {
            matches!(
                h,
                Hint::TemporaryScoreTags(_) | Hint::ScoreDamageIfTagged(_)
            )
        }) || effects(id, Event::Scored)
            .any(|e| matches!(e, Effect::Tag(_) | Effect::Damage(..)));
        if !matters
            && !(projecting
                && near_win(
                    &self.seat.view.corp,
                    i64::from(id.card().points.unwrap_or_default()),
                ))
        {
            return None;
        }
        let need = (p
            .advancement
            .or_else(|| id.card().advancement.map(i64::from))?
            - p.counters.advancement)
            .max(0);
        let offer = |kind| {
            self.seat.view.offers.iter().position(|a| {
                a.kind == kind
                    && a.card.as_ref() == Some(&p.uid)
                    && !a.play_warning
                    && !a.secondary
                    && (kind != "play" || a.server.as_deref() == Some("new"))
            })
        };
        if !installed {
            let index = offer("play");
            if index.is_none() && (!projecting || !p.uid.is_empty()) {
                return None;
            }
            self.moves.push(Move {
                action: index,
                play: Play::Install(id),
                price: index.map_or(0, |i| cost(&self.seat.view.offers[i])),
                clicks: 1,
                uses: 1,
                effect: Step::Install,
            });
        }
        if need > 0 {
            for scored in &self.seat.view.corp.scored {
                if scored.suppressed || scored.counters.agenda <= 0 {
                    continue;
                }
                let Some(source) = scored.id else { continue };
                let Some(d) = definition(source) else {
                    continue;
                };
                for a in d.abilities {
                    let Cost::Agenda(price) = a.cost else {
                        continue;
                    };
                    let Some(n) = crate::corp::placement_count(
                        a.effects(),
                        installed && !p.installed_this_turn,
                    ) else {
                        continue;
                    };
                    let uses = scored.counters.agenda / i64::from(price.max(1));
                    self.moves.push(Move {
                        action: self.seat.view.offers.iter().position(|a| {
                            a.kind == "ability" && a.card.as_ref() == Some(&scored.uid)
                        }),
                        play: Play::Ability(source),
                        price: 0,
                        clicks: 0,
                        uses,
                        effect: Step::Place(n),
                    });
                }
            }
            let action = offer("advance");
            self.moves.push(Move {
                action,
                play: Play::Advance,
                price: action.map_or(1, |i| cost(&self.seat.view.offers[i])),
                clicks: 1,
                uses: need,
                effect: Step::Advance,
            });
        }
        self.moves.push(Move {
            action: offer("score"),
            play: Play::Score(id),
            price: 0,
            clicks: 0,
            uses: 1,
            effect: Step::Score,
        });
        Some(State {
            race,
            won: false,
            installed,
            need,
        })
    }
}

impl Seat<'_> {
    pub(crate) fn damage_discovery(&self) -> Option<Forecast> {
        if self.level != ARCHITECT || self.flatline_blocked() {
            return None;
        }
        self.discovery_after(&[], None, self.race())
    }

    pub(super) fn discovery_after(
        &self,
        fetched: &[Seen],
        first: Option<usize>,
        race: Race,
    ) -> Option<Forecast> {
        let mut moves = Vec::new();
        let mut resources = Vec::new();
        let mut possible = false;
        for p in self.hand.iter().chain(fetched) {
            let Some(id) = p.id else {
                continue;
            };
            let card = id.card();
            if card.kind != Kind::Operation || card.has_subtype("terminal") {
                continue;
            }
            let Some(d) = definition(id) else {
                continue;
            };
            let action = self.view.offers.iter().position(|a| {
                a.kind == "play"
                    && a.card.as_ref() == Some(&p.uid)
                    && !a.secondary
                    && !a.play_warning
            });
            if action.is_none() && !self.conditions(d, 99, false) {
                continue;
            }
            let offer = action.map(|i| &self.view.offers[i]);
            let clicks = offer.map_or_else(
                || if card.has_subtype("double") { 2 } else { 1 },
                |a| a.click_cost.max(1),
            );
            let price = offer.map_or(i64::from(card.cost.unwrap_or_default()), cost);
            let hit = self.shot(p, d, 99);
            let effect = if hit.matters() {
                possible |= hit.damage > 0;
                Step::Attack
            } else if let [Effect::GainClicks(n)] = d.play {
                Step::ExtraClicks(i64::from(*n))
            } else if let Some(n) = d.ai.iter().find_map(|h| match *h {
                Hint::Refill {
                    credits,
                    lose_click: false,
                    ..
                } => Some(i64::from(credits)),
                _ => None,
            }) {
                Step::Income(n)
            } else if let [Effect::Gain(n)] = d.play {
                Step::Income(i64::from(*n))
            } else {
                continue;
            };
            let m = Move {
                action,
                play: Play::Operation(id),
                price,
                clicks,
                uses: 1,
                effect,
            };
            if matches!(effect, Step::Attack) {
                moves.push(m);
            } else {
                resources.push(m);
            }
        }
        if !possible && first.is_none() {
            return None;
        }
        for (i, uses, n) in self.stored_tags() {
            let Some(id) = self.view.offers[i].id else {
                continue;
            };
            moves.push(Move {
                action: Some(i),
                play: Play::Ability(id),
                price: 0,
                clicks: 0,
                uses,
                effect: Step::Tags(n),
            });
        }
        if let Some(i) = self.view.offers.iter().position(|a| a.kind == "credit") {
            resources.push(Move {
                action: Some(i),
                play: Play::Credit,
                price: 0,
                clicks: 1,
                uses: self.clicks,
                effect: Step::Income(1),
            });
        }
        let mut search = Search {
            seat: self,
            moves,
            visits: 1500,
            #[cfg(test)]
            path: Vec::new(),
        };
        let root = search.moves.len();
        search.moves.append(&mut resources);
        let state = State {
            race,
            won: false,
            installed: false,
            need: 0,
        };
        if let Some(win) = search.visit(state, first, 0) {
            return Some(win);
        }
        // Evaluate one agenda at a time. A single operation or physical
        // tag source cannot be used twice, including across the score.
        let sites = self
            .view
            .servers
            .iter()
            .flat_map(|s| s.root.iter())
            .map(|p| (p, true));
        for (p, installed) in sites.chain(self.hand.iter().chain(fetched).map(|p| (p, false))) {
            let len = search.moves.len();
            if let Some(state) = search.score_moves(p, installed, race, first.is_some()) {
                let added = search.moves.len() - len;
                search.moves[root..].rotate_right(added);
                let win = search.visit(state, first, 0);
                if win.is_some() {
                    return win;
                }
                search.moves.drain(root..root + added);
            }
        }
        None
    }
}
