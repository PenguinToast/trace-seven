//! Search targets are drawn only from the registered list less observed
//! copies. Plan the smallest set of searches that unlocks a finish, then
//! commit only the first target to the existing physical-source intent.
use super::*;
use trace7_rules::cards::{CorpEffect, ai::ScoringTool, orders::Search};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Scope {
    Agenda,
    Any,
}

fn scope(a: &Offer) -> Option<Scope> {
    let d = rules(a)?;
    if a.kind == "ability"
        && d.ai
            .iter()
            .any(|h| matches!(h, Hint::Scoring(ScoringTool::Search)))
    {
        Some(Scope::Any)
    } else if a.kind == "play"
        && d.play
            .iter()
            .any(|e| matches!(e, Effect::Corp(CorpEffect::ToHq(Search::Agenda))))
    {
        Some(Scope::Agenda)
    } else {
        None
    }
}

struct Source {
    index: usize,
    scope: Scope,
    price: i64,
    clicks: i64,
    uses: usize,
}

pub(crate) struct SearchLine {
    pub first: usize,
    pub title: PrintId,
    #[cfg(test)]
    pub searches: Vec<PrintId>,
    #[cfg(test)]
    pub sequence: Vec<discovery::Play>,
}

pub(super) fn useful(id: PrintId) -> bool {
    let Some(d) = definition(id) else {
        return false;
    };
    match id.card().kind {
        Kind::Agenda => true,
        Kind::Operation => {
            d.play.iter().any(|e| {
                matches!(
                    e,
                    Effect::Tag(_) | Effect::GainClicks(_) | Effect::Damage(..)
                )
            }) || d.ai.iter().any(|h| {
                matches!(
                    h,
                    Hint::MeatPerTag(_) | Hint::DamagePerTag { .. } | Hint::TaggedDamage { .. }
                )
            })
        }
        _ => false,
    }
}

impl Seat<'_> {
    fn search_sources(&self) -> impl Iterator<Item = Source> + '_ {
        self.view
            .offers
            .iter()
            .enumerate()
            .filter_map(|(index, a)| {
                if a.secondary || a.play_warning || a.early_answer {
                    return None;
                }
                let scope = scope(a)?;
                let uses = match scope {
                    Scope::Any => {
                        self.view
                            .corp
                            .scored
                            .iter()
                            .find(|p| a.card.as_ref() == Some(&p.uid))?
                            .counters
                            .agenda as usize
                    }
                    Scope::Agenda => 1,
                };
                if uses == 0 {
                    return None;
                }
                Some(Source {
                    index,
                    scope,
                    price: cost(a),
                    clicks: a.click_cost.max(i64::from(a.kind == "play")),
                    uses,
                })
            })
    }

    /// Repricing a new menu after the first search can shorten the line.
    /// Prefer a restricted search for an agenda, saving unrestricted
    /// counters for the other operations when both searches are needed.
    pub(crate) fn search_finish(&self) -> Option<SearchLine> {
        if self.level != ARCHITECT || self.view.phase != "action" || self.clicks <= 0 {
            return None;
        }
        let mut sources = self.search_sources().collect::<Vec<_>>();
        if sources.is_empty() {
            return None;
        }
        sources.sort_by_key(|s| s.scope == Scope::Any);
        let pool = self.remaining_corp_deck()?;
        let titles: Vec<_> = pool.keys().copied().filter(|&id| useful(id)).collect();
        let accelerates = self.hand.iter().any(|p| {
            rules(p).is_some_and(|d| d.play.iter().any(|e| matches!(e, Effect::GainClicks(_))))
        }) || self
            .view
            .servers
            .iter()
            .flat_map(|s| &s.root)
            .any(|p| crate::corp::local_discount(p) > 0)
            || self.view.corp.scored.iter().any(|p| {
                p.counters.agenda > 0
                    && rules(p).is_some_and(|d| {
                        d.abilities
                            .iter()
                            .any(|a| crate::corp::placement_count(a.effects(), false).is_some())
                    })
            });
        let can_attack = self.view.runner.tagged()
            || self
                .hand
                .iter()
                .any(|p| rules(p).is_some_and(|d| self.shot(p, d, 99).matters()));
        let mut budget = 96usize;
        let mut test = |first: &Source, a: PrintId, other: Option<(&Source, PrintId)>| {
            if a.card().kind == Kind::Agenda {
                if let Some((_, b)) = other {
                    // The tactical line has a single scoring target.
                    if b.card().kind == Kind::Agenda {
                        return None;
                    }
                } else if !accelerates
                    && !(can_attack
                        && definition(a).is_some_and(|d| {
                            d.ai.iter().any(|h| {
                                matches!(
                                    h,
                                    Hint::TemporaryScoreTags(_) | Hint::ScoreDamageIfTagged(_)
                                )
                            })
                        }))
                {
                    return None;
                }
            }
            let mut race = self.race();
            let mut fetched = Vec::new();
            for (source, id) in std::iter::once((first, a)).chain(other) {
                if source.scope == Scope::Agenda && id.card().kind != Kind::Agenda {
                    return None;
                }
                if source.price > race.funds || source.clicks > race.clicks {
                    return None;
                }
                race.clicks -= source.clicks;
                race.funds -= source.price;
                fetched.push(Seen {
                    id: Some(id),
                    ..Default::default()
                });
            }
            budget = budget.checked_sub(1)?;
            let line = self.discovery_after(&fetched, Some(first.index), race)?;
            Some(SearchLine {
                first: line.first,
                title: a,
                #[cfg(test)]
                searches: fetched.iter().filter_map(Visible::print).collect(),
                #[cfg(test)]
                sequence: line.sequence,
            })
        };
        for first in &sources {
            for &a in &titles {
                if let Some(win) = test(first, a, None) {
                    return Some(win);
                }
            }
        }
        for (i, first) in sources.iter().enumerate() {
            for second in &sources[i..] {
                if first.index == second.index && first.uses < 2 {
                    continue;
                }
                for &a in &titles {
                    for &b in &titles {
                        if a == b && pool[&a] < 2 {
                            continue;
                        }
                        if let Some(win) = test(first, a, Some((second, b))) {
                            return Some(win);
                        }
                    }
                }
            }
        }
        None
    }

    pub(crate) fn tutor_goal(&self, chosen: &Offer) -> Option<PrintId> {
        scope(chosen)?;
        let plan = self.search_finish()?;
        std::ptr::eq(chosen, &self.view.offers[plan.first]).then_some(plan.title)
    }
}

impl Seat<'_> {
    /// A search granted by a score costs no clicks. Project the actual
    /// post-score balance before choosing a non-agenda from the known list.
    pub(crate) fn score_search(&self, agenda: Option<PrintId>, fee: i64) -> Option<PrintId> {
        use trace7_rules::cards::{Event, effects};
        let mut race = self.race();
        race.funds -= fee;
        if let Some(id) = agenda {
            for e in effects(id, Event::Scored) {
                if let Effect::Gain(n) = e {
                    race.funds += i64::from(n);
                }
            }
        }
        self.remaining_corp_deck()?
            .keys()
            .copied()
            .filter(|&id| id.card().kind != Kind::Agenda && useful(id))
            .find(|&id| {
                self.discovery_after(
                    &[Seen {
                        id: Some(id),
                        ..Default::default()
                    }],
                    Some(0),
                    race,
                )
                .is_some()
            })
    }
}
