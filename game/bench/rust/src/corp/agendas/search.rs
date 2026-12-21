//! Optional agenda searches during scoring. Keep the original scored card as
//! the event source even after a different agenda is added to the score area.
use super::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Zone {
    Hand,
    Deck,
    Archives,
}

#[derive(Clone, Copy, Debug)]
pub(super) enum Step {
    Draw,
    Add(Zone),
    Central,
    Reveal(Zone),
    Move(Zone, usize),
}

impl Zone {
    fn cards(self, g: &Game) -> &[CardId] {
        match self {
            Self::Hand => &g.deal.corp.hand,
            Self::Deck => &g.deal.corp.deck,
            Self::Archives => &g.discard[0],
        }
    }

    fn remove(self, g: &mut Game, i: usize) -> CardId {
        match self {
            Self::Hand => g.deal.corp.hand.remove(i),
            Self::Deck => g.deal.corp.deck.remove(i),
            Self::Archives => {
                g.reactions
                    .remove_archive(&mut g.archives_public, g.run.as_mut(), i);
                g.discard[0].remove(i)
            }
        }
    }
}

pub(super) fn focus(g: &Game) -> Option<Value> {
    if let Some(Step::Move(z, i)) = g.identity.agendas.search {
        let id = z.cards(g)[i];
        let mut face = json!({"id":card(id).id,"advancement":servers::requirement(g,id)});
        if z == Zone::Archives && !g.archives_public[i] {
            face["facedown"] = json!(true);
        }
        return Some(face);
    }
    None
}

fn choose(mode: &'static str, purpose: Option<&'static str>) -> Action {
    Action {
        kind: "choice",
        mode: Some(mode),
        purpose,
        ..Default::default()
    }
}

pub(in crate::corp) fn start(g: &mut Game, id: CardId) {
    let step = match card(id).id.as_str() {
        "let_them_dream" => Step::Central,
        "kingmaking" => Step::Draw,
        _ => Step::Add(Zone::Archives),
    };
    if step.offer(g) {
        offer_agenda(g, id);
    }
}

impl Step {
    fn offer(self, g: &mut Game) -> bool {
        if let Self::Reveal(z) | Self::Add(z) = self
            && !z
                .cards(g)
                .iter()
                .enumerate()
                .any(|(i, &id)| self.valid(g, i, id))
        {
            if z == Zone::Deck {
                shuffle(g);
            }
            return false;
        }
        g.identity.agendas.search = Some(self);
        true
    }

    fn valid(self, g: &Game, i: usize, id: CardId) -> bool {
        card(id).kind == Kind::Agenda
            && match self {
                Self::Add(Zone::Hand) => card(id).points.unwrap_or(0) <= 1,
                Self::Add(Zone::Archives) => !g.archives_public[i],
                _ => true,
            }
    }

    pub(super) fn choices(self, g: &Game, out: &mut Vec<Action>) {
        match self {
            Self::Draw => out.extend(["0", "1", "2", "3"].map(|m| choose(m, Some("draw")))),
            Self::Central => out.extend(
                ["hq", "rd", "archives", "decline"].map(|m| choose(m, Some("targetServer"))),
            ),
            Self::Move(..) => out.extend(["hq", "bottom"].map(|m| choose(m, None))),
            Self::Reveal(z) | Self::Add(z) => {
                let start = out.len();
                for (i, &id) in z.cards(g).iter().enumerate() {
                    if self.valid(g, i, id) {
                        out.push(Action {
                            kind: "select",
                            id: Some(id),
                            hand: (z == Zone::Hand).then_some(i),
                            archives: (z == Zone::Archives).then_some(i),
                            stack_slot: (z == Zone::Deck).then_some(i),
                            ..Default::default()
                        });
                    }
                }
                if z == Zone::Deck {
                    out[start..].sort_by_key(crate::menu::search_key);
                }
                // Let Them Dream can fail a filtered search in R&D only.
                // The initial server selection remains optional.
                if g.menu_pool.is_none() || z == Zone::Deck || matches!(self, Self::Add(_)) {
                    out.push(choose("decline", None));
                }
            }
        }
    }

    pub(super) fn resolve(
        self,
        g: &mut Game,
        a: Action,
        resume: Phase,
    ) -> Result<(), &'static str> {
        match self {
            Self::Draw => {
                let n = a.mode.unwrap().parse().unwrap();
                if g.deal.draw(true, n).is_err() {
                    g.winner = Some(Side::Runner);
                    g.reason = Some("exhaustion");
                } else if Self::Add(Zone::Hand).offer(g) {
                    return Ok(());
                }
            }
            Self::Add(z) => {
                if let Some(i) = a.hand.or(a.archives) {
                    let id = z.remove(g, i);
                    g.scored[0].push(id);
                    g.points[0] += i16::from(card(id).points.ok_or("Missing agenda points")?);
                    if g.points[0] >= i16::from(g.goal(Side::Corp)) {
                        g.winner = Some(Side::Corp);
                        g.reason = Some("points");
                    }
                }
            }
            Self::Central => {
                let zone = match a.mode {
                    Some("hq") => Some(Zone::Hand),
                    Some("rd") => Some(Zone::Deck),
                    Some("archives") => Some(Zone::Archives),
                    _ => None,
                };
                if zone.is_some_and(|z| Self::Reveal(z).offer(g)) {
                    return Ok(());
                }
            }
            Self::Reveal(z) => {
                let mut target = a.hand.or(a.archives).or(a.stack_slot);
                if z == Zone::Deck {
                    // Shuffle the entire deck before moving the selected copy.
                    // Re-identifying it by print afterwards biases duplicates.
                    let deck = &mut g.deal.corp.deck;
                    for i in (1..deck.len()).rev() {
                        if let Some(samples) = &mut g.samples {
                            samples.push(i + 1);
                        }
                        let j = g.deal.chance.random(i + 1);
                        deck.swap(i, j);
                        target = target.map(|t| {
                            if t == i {
                                j
                            } else if t == j {
                                i
                            } else {
                                t
                            }
                        });
                    }
                }
                if let Some(i) = target {
                    crate::identity::reveal(g);
                    Self::Move(z, i).offer(g);
                    return Ok(());
                }
            }
            Self::Move(z, i) => {
                let id = z.remove(g, i);
                if a.mode == Some("bottom") {
                    g.deal.corp.deck.push(id);
                } else {
                    g.deal.corp.hand.push(id);
                }
            }
        }
        g.servers.agenda = None;
        if g.winner.is_some() {
            g.phase = Phase::Finished;
            return Ok(());
        }
        g.phase = resume;
        crate::identity::after_score(g)
    }
}

#[cfg(test)]
#[test]
fn dream_may_fail_only_a_deck_search_under_current_rules() {
    use crate::{catalog::id, menu::test_game, menu_pool::Pool};
    let mut g = test_game(Side::Corp, &["hybrid_release"], 3, 5);
    g.discard[0] = g.deal.corp.hand.clone();
    g.deal.corp.deck = g.deal.corp.hand.clone();
    for zone in [Zone::Hand, Zone::Archives, Zone::Deck] {
        for pool in [None, Some(Pool::Open)] {
            g.menu_pool = pool;
            let mut options = Vec::new();
            Step::Reveal(zone).choices(&g, &mut options);
            assert_eq!(options[0].id, Some(id("hybrid_release").unwrap()));
            assert_eq!(
                options.last().unwrap().mode == Some("decline"),
                pool.is_none() || zone == Zone::Deck
            );
        }
    }
    g.deal.corp.hand = vec![id("hedge_fund").unwrap()];
    assert!(!Step::Reveal(Zone::Hand).offer(&mut g));
    assert!(g.identity.agendas.search.is_none());
}
