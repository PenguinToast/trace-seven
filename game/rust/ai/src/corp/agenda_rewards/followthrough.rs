//! Score benefits that require paying with other cards or choosing a second
//! effect. Price the plan before paying, then pick only from current offers.
use super::*;

fn conversion(d: &Definition) -> Option<(&'static str, i64)> {
    use trace7_rules::cards::orders::Batch;
    d.play.iter().find_map(|&effect| match effect {
        Effect::Corp(CorpEffect::Batch(batch @ Batch::TrashRezzed { max: Some(n) })) => {
            Some((d.batch_plan(batch).ice_subtype?, i64::from(n)))
        }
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
            .and_then(Definition::score_turn_tags)
            .map_or(0, i64::from)
}
impl Seat<'_> {
    fn layers_available(&self, kind: &str) -> i64 {
        self.view
            .servers
            .iter()
            .flat_map(|s| &s.ice)
            .filter(|p| p.rezzed && p.ice_has_type(kind))
            .count() as i64
    }
    pub(in crate::corp) fn convertible_layers(&self, d: &Definition) -> Option<i64> {
        let (kind, maximum) = conversion(d)?;
        Some(maximum.min(self.layers_available(kind)))
    }
    fn select_layer(&self) -> Option<usize> {
        use trace7_rules::observation::Interaction;
        let menu = &self.view.offers;
        let need = self
            .view
            .servers
            .iter()
            .flat_map(Server::root_contents)
            .filter(|p| agenda(*p) && !p.cannot_score)
            .map(left)
            .filter(|n| *n > 0)
            .min()?;
        if let Some(done) = menu.iter().position(|a| {
            matches!(a.interaction, Some(Interaction::CommitSelection { selected }) if selected >= need as usize)
        }) {
            return Some(done);
        }
        menu.iter()
            .enumerate()
            .filter(|(_, a)| {
                a.kind == OfferKind::Select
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
                    matches!(s.id.as_str(), "rd" | "hq") || s.root_contents().any(agenda)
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
            if !legal(a) || a.kind != OfferKind::Play {
                return None;
            }
            let cost_in_agendas = rules(a)?.forfeits_to_repeat_score()?;
            let effect = corp.scored.iter().max_by_key(|p| score_tags(p))?;
            let tags = score_tags(effect);
            if tags == 0
                || corp
                    .forfeitable_agendas()
                    .filter(|p| p.uid != effect.uid)
                    .count()
                    < cost_in_agendas
            {
                return None;
            }
            self.lethal_after_replay(a, tags).then_some(i)
        })
    }
    pub(in crate::corp) fn operation_search(&self) -> Option<(usize, crate::plans::Value)> {
        if self.view.corp.deck == 0 {
            return None;
        }
        self.view
            .offers
            .iter()
            .enumerate()
            .filter(|(_, a)| {
                let a = *a;
                a.kind == OfferKind::Play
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
            })
            .filter_map(|(i, a)| Some((i, self.searched_value(a)?)))
            .max_by_key(|&(i, v)| (v, std::cmp::Reverse(i)))
    }

    /// Spend a turn's clicks ahead of scoring development only for a
    /// funded hit, a useful removal or a return above basic credits. Estimate
    /// the remaining prints from our registration and visible zones.
    fn searched_value(&self, search: &Offer) -> Option<crate::plans::Value> {
        use crate::plans::Value;
        if self.level != ARCHITECT
            || !matches!(
                rules(search).and_then(|d| d.order_rule),
                Some(Rule::PlayFromDeck { subtype: None, .. })
            )
        {
            return Some(Value::new(0.5));
        }
        let Some(pool) = self.remaining_corp_deck() else {
            return Some(Value::new(0.5));
        };
        // The searching operation leaves HQ. Account for that copy
        // before pricing a payout that depends on the remaining hand.
        let hand: Vec<_> = self
            .hand
            .iter()
            .filter(|p| Some(&p.uid) != search.card.as_ref())
            .cloned()
            .collect();
        let next = Seat {
            hand: &hand,
            credits: self.credits - cost(search),
            clicks: self.clicks - search.click_cost,
            estimates: Default::default(),
            new_server: Server::default(),
            ..*self
        };
        pool.keys()
            .filter_map(|&id| next.search_target(id, cost(search), search.click_cost))
            .max()
    }

    fn search_target(&self, id: PrintId, paid: i64, spent: i64) -> Option<crate::plans::Value> {
        use crate::plans::Value;
        let extra = (play_clicks(id) - 1).max(0);
        if extra > self.clicks
            || id.card().kind != Kind::Operation
            || definition(id).is_none_or(|d| !self.conditions(d, self.view.runner.tags, false))
        {
            return None;
        }
        let (damage, removal, gain) = self.searched_operation(id);
        if damage > 0 {
            let grip = self.view.runner.hand_size as i64;
            Some(Value::new(damage as f64 / (grip + 1) as f64).win(damage > grip))
        } else if removal >= 20 && !self.hand.iter().any(|p| p.id == Some(id)) {
            Some(Value::new((removal as f64 / 40.).min(0.9)))
        } else if gain > paid + spent + extra {
            Some(Value::new(((gain - paid) as f64 / 4.).min(0.9)).immediate(gain as f64))
        } else {
            None
        }
    }

    /// Only the first click is waived. Reserve the operation's own
    /// price before considering an additional bid.
    fn searched_operation(&self, id: PrintId) -> (i64, i64, i64) {
        let price = i64::from(id.card().cost.unwrap_or_default());
        if id.card().kind != Kind::Operation || price > self.credits {
            return (0, 0, 0);
        }
        let Some(d) = definition(id) else {
            return (0, 0, 0);
        };
        let play = Offer {
            kind: OfferKind::Play,
            id: Some(id),
            credit_cost: price,
            ..Default::default()
        };
        let paid = Seat {
            credits: self.credits - price,
            estimates: Default::default(),
            new_server: Server::default(),
            ..*self
        };
        (
            paid.strike(&play, d, self.view.runner.tags).damage,
            paid.removal_operation(d)
                .filter(|&value| value >= 20)
                .unwrap_or_default(),
            self.cash_gain(&play),
        )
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
                        && a.kind == OfferKind::Select
                        && printed(a).is_some_and(|c| c.kind == Kind::Ice)
            });
        }
        if effects(f.id?, Event::Scored).any(|e| matches!(e, Effect::Corp(CorpEffect::PlayCurrent)))
        {
            return menu
                .iter()
                .enumerate()
                .filter(|(_, a)| {
                    a.kind == OfferKind::Select
                        && !a.unselect
                        && printed(*a).is_some_and(|c| c.has_subtype("current"))
                })
                .filter(|(_, a)| {
                    !self.shared_hard_policy()
                        || self.view.corp.active_current != a.id
                        || printed(*a).is_some_and(|c| c.cost == Some(0))
                })
                .max_by_key(|(_, a)| {
                    let fee = printed(*a).and_then(|c| c.cost).map_or(0, i64::from);
                    let current = self.current_denial(a, fee).unwrap_or_default();
                    let clicks = rules(*a).is_some_and(|d| {
                        d.modifiers
                            .iter()
                            .any(|m| matches!(m, Modifier::FirstBasicRunClicks(1..)))
                    });
                    current.max(if clicks { 72 } else { 0 })
                })
                .map(|(i, _)| i)
                .or_else(|| menu.iter().position(|a| a.answer == Some(false)));
        }
        if matches!(d.order_rule, Some(Rule::PlayFromDeck { .. })) {
            return menu
                .iter()
                .enumerate()
                .filter(|(_, a)| {
                    a.kind == OfferKind::Select
                        && !a.unselect
                        && printed(*a).is_some_and(|c| c.kind == Kind::Operation)
                })
                .max_by_key(|(_, a)| {
                    if self.level == ARCHITECT
                        && matches!(d.order_rule, Some(Rule::PlayFromDeck { subtype: None, .. }))
                        && let Some(id) = a.id
                    {
                        let paid = i64::from(printed(f).and_then(|p| p.cost).unwrap_or_default());
                        let spent = f.id.map_or(1, play_clicks);
                        return (
                            self.search_target(id, paid, spent),
                            self.searched_operation(id),
                        );
                    }
                    (
                        None,
                        (
                            rules(*a)
                                .map_or(0, |d| self.strike(*a, d, self.view.runner.tags).damage),
                            0,
                            0,
                        ),
                    )
                })
                .map(|(i, _)| i);
        }
        if conversion(d).is_some() {
            return menu
                .iter()
                .position(|a| a.kind == OfferKind::Select && agenda(a) && !a.unselect)
                .or_else(|| self.select_layer());
        }
        if d.forfeits_to_repeat_score().is_some() {
            let effect = self.view.corp.scored.iter().max_by_key(|p| score_tags(p))?;
            return menu
                .iter()
                .enumerate()
                .filter(|(_, a)| a.kind == OfferKind::Select && agenda(*a) && !a.unselect)
                .min_by_key(|(_, a)| {
                    let replay = a.pick_purpose == Some(PickPurpose::RepeatScore);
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
