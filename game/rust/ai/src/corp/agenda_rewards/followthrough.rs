//! Score benefits that require paying with other cards or choosing a second
//! effect. Price the plan before paying, then pick only from current offers.
use super::*;

fn conversion(d: &Definition) -> Option<(&'static str, i64)> {
    d.ai.iter().find_map(|hint| match *hint {
        Hint::AdvanceFromIce { subtype, max } => Some((subtype, i64::from(max))),
        _ => None,
    })
}
fn replay_cost(d: &Definition) -> Option<usize> {
    d.ai.iter().find_map(|hint| match hint {
        Hint::ReplayScore(n) => Some(usize::from(*n)),
        _ => None,
    })
}
fn score_tags(p: &Seen) -> i64 {
    let regular = p.id.map_or(0, |id| {
        effects(id, Event::Scored)
            .filter_map(|e| match e {
                Effect::Tag(n) => Some(i64::from(n)),
                _ => None,
            })
            .sum()
    });
    regular
        + rules(p)
            .into_iter()
            .flat_map(|d| d.ai)
            .filter_map(|hint| match hint {
                Hint::TemporaryScoreTags(n) => Some(i64::from(*n)),
                _ => None,
            })
            .sum::<i64>()
}
impl Seat<'_> {
    fn layers_available(&self, kind: &str) -> i64 {
        self.view
            .servers
            .iter()
            .flat_map(|s| &s.ice)
            .filter(|p| {
                p.rezzed
                    && p.ice_types.as_ref().map_or_else(
                        || printed(*p).is_some_and(|c| c.has_subtype(kind)),
                        |types| types.contains(&kind),
                    )
            })
            .count() as i64
    }
    pub(in crate::corp) fn convertible_layers(&self, d: &Definition) -> Option<i64> {
        let (kind, maximum) = conversion(d)?;
        Some(maximum.min(self.layers_available(kind)))
    }
    fn select_layer(&self, d: &Definition) -> Option<usize> {
        let menu = &self.view.offers;
        let chosen = self.layers_available(conversion(d)?.0)
            - menu
                .iter()
                .filter(|a| {
                    a.kind == "select"
                        && !a.unselect
                        && printed(*a).is_some_and(|p| p.kind == Kind::Ice)
                })
                .count() as i64;
        let need = self
            .view
            .servers
            .iter()
            .flat_map(|s| &s.root)
            .filter(|p| agenda(*p) && !p.cannot_score)
            .map(left)
            .filter(|n| *n > 0)
            .min()?;
        if chosen >= need {
            return menu
                .iter()
                .position(|a| a.mode.as_deref() == Some("done") || a.answer == Some(false));
        }
        menu.iter()
            .enumerate()
            .filter(|(_, a)| {
                a.kind == "select"
                    && !a.unselect
                    && printed(*a).is_some_and(|p| p.kind == Kind::Ice)
            })
            .min_by_key(|(_, a)| {
                let site = self
                    .view
                    .servers
                    .iter()
                    .find(|s| s.ice.iter().any(|p| Some(&p.uid) == a.card.as_ref()));
                let central = site.is_some_and(|s| {
                    matches!(s.id.as_str(), "rd" | "hq") || s.root.iter().any(agenda)
                });
                (central, printed(*a).and_then(|p| p.cost))
            })
            .map(|(i, _)| i)
    }
    pub(in crate::corp) fn replay_for_kill(&self) -> Option<usize> {
        if self.level != ARCHITECT || self.view.runner.tags > 0 || self.clicks < 2 {
            return None;
        }
        let corp = &self.view.corp;
        self.view.offers.iter().enumerate().find_map(|(i, a)| {
            if !legal(a) || a.kind != "play" {
                return None;
            }
            let cost_in_agendas = replay_cost(rules(a)?)?;
            let effect = corp.scored.iter().max_by_key(|p| score_tags(p))?;
            let tags = score_tags(effect);
            if tags == 0
                || corp
                    .scored
                    .iter()
                    .filter(|p| {
                        p.uid != effect.uid
                            && p.id.is_some_and(trace7_rules::cards::rez::forfeitable)
                    })
                    .count()
                    < cost_in_agendas
            {
                return None;
            }
            self.lethal_after_replay(a, tags).then_some(i)
        })
    }
    pub(in crate::corp) fn operation_search(&self) -> Option<usize> {
        self.view.offers.iter().position(|a| {
            a.kind == "play"
                && legal(a)
                && rules(a).is_some_and(|d| {
                    matches!(
                        d.play,
                        [Effect::Corp(CorpEffect::Orders(
                            trace7_rules::cards::Orders::PlayOperations {
                                origin: trace7_rules::cards::Origin::Deck,
                                ..
                            }
                        ))]
                    )
                })
                && cost(a) < self.credits
                && self.view.corp.deck > 0
        })
    }
    pub(in crate::corp) fn agenda_resolution(&self) -> Option<usize> {
        let menu = &self.view.offers;
        let f = self.view.focus.as_ref()?;
        let d = rules(f)?;
        if d.ai.iter().any(|h| matches!(h, Hint::SearchRezzedCopy)) {
            let spare = self.view.corp.deck > 1;
            return menu.iter().position(|a| {
                a.answer == Some(spare)
                    || spare
                        && a.kind == "select"
                        && printed(a).is_some_and(|c| c.kind == Kind::Ice)
            });
        }
        if effects(f.id?, Event::Scored).any(|e| matches!(e, Effect::Corp(CorpEffect::PlayCurrent)))
        {
            return menu
                .iter()
                .enumerate()
                .filter(|(_, a)| {
                    a.kind == "select"
                        && !a.unselect
                        && printed(*a).is_some_and(|c| c.has_subtype("current"))
                })
                .max_by_key(|(_, a)| {
                    rules(*a).is_some_and(|d| {
                        d.modifiers
                            .iter()
                            .any(|m| matches!(m, Modifier::FirstBasicRunClicks(1..)))
                    })
                })
                .map(|(i, _)| i);
        }
        if matches!(d.order_rule, Some(Rule::PlayFromDeck { .. })) {
            return menu
                .iter()
                .enumerate()
                .filter(|(_, a)| {
                    a.kind == "select"
                        && !a.unselect
                        && printed(*a).is_some_and(|c| c.kind == Kind::Operation)
                })
                .max_by_key(|(_, a)| {
                    rules(*a).map_or(0, |d| self.strike(*a, d, self.view.runner.tags).damage)
                })
                .map(|(i, _)| i);
        }
        if conversion(d).is_some() {
            return menu
                .iter()
                .position(|a| a.kind == "select" && agenda(a) && !a.unselect)
                .or_else(|| self.select_layer(d));
        }
        if replay_cost(d).is_some() {
            let effect = self.view.corp.scored.iter().max_by_key(|p| score_tags(p))?;
            return menu
                .iter()
                .enumerate()
                .filter(|(_, a)| a.kind == "select" && agenda(*a) && !a.unselect)
                .min_by_key(|(_, a)| {
                    let replay = a.pick_purpose == Some("repeatScore");
                    (
                        (a.card.as_ref() == Some(&effect.uid)) != replay,
                        printed(*a).and_then(|p| p.points),
                    )
                })
                .map(|(i, _)| i);
        }
        None
    }
}
