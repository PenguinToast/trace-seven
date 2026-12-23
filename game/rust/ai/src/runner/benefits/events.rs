//! Card-owned replacement costs and delayed rewards. Recheck the route
//! after a run has actually spent a counter, a click or a credit.
use super::*;
use trace7_rules::cards::selection::RunnerPile;

impl Seat<'_> {
    pub(in crate::runner) fn reorder_value(&self, site: &Server, visits: i64) -> i64 {
        let Some(price) = self.return_crossing(site) else {
            return if visits > 1
                && self.clicks >= visits
                && site
                    .ice
                    .iter()
                    .all(|p| p.rezzed && self.route_price(p).is_some())
                && self.can_repeat_layers(site, visits as usize)
            {
                480
            } else {
                -600
            };
        };
        let affordable = self.clicks >= visits * price.clicks
            && self.credits + self.view.corp.bad_pub
                >= visits * (price.credits - self.view.corp.bad_pub).max(0)
            && self.hand.len() as i64 >= visits * price.cards
            && self.can_repeat_layers(site, visits as usize);
        if affordable { 480 } else { -600 }
    }
    pub(super) fn open_winning_layer(&self) -> Option<usize> {
        if self.clicks < 2 {
            return None;
        }
        let i = self.view.offers.iter().position(|a| {
            a.kind == "play"
                && rules(a).is_some_and(|d| {
                    matches!(d.play, [Effect::RunnerPile(RunnerPile::AddPrimarySubtypes)])
                })
        })?;
        self.view
            .servers
            .iter()
            .find(|site| {
                self.visible_win(site)
                    && site
                        .ice
                        .iter()
                        .filter(|ice| ice.rezzed && self.route_price(ice).is_none())
                        .count()
                        == 1
                    && self
                        .rig()
                        .any(|p| rules(p).is_some_and(|d| d.breaker.is_some()))
            })
            .map(|_| i)
    }

    pub(super) fn event_followup(&self, d: &Definition) -> Option<usize> {
        let v = self.view;
        let menu = &v.offers;
        let answer = |yes| menu.iter().position(|a| a.answer == Some(yes));
        let stop = || {
            menu.iter().position(|a| {
                a.answer == Some(false)
                    || a.mode
                        .as_deref()
                        .is_some_and(|m| matches!(m, "done" | "decline"))
            })
        };
        for h in d.ai {
            match *h {
                Hint::ReturnToClearTags => return answer(v.runner.tags > 0),
                Hint::OnStealTagOrDamage(n) => {
                    let cover = v.runner.hand_size as i64;
                    let after = cover - i64::from(n);
                    return answer(
                        after < 0
                            || self.clicks > 0
                                && self.credits >= v.runner.remove_tag_price.unwrap_or(2)
                            || !self.memory.knowledge.tag_plan(self.opponent),
                    );
                }
                Hint::PayForRevealedPrograms => {
                    let best = menu
                        .iter()
                        .enumerate()
                        .filter_map(|(i, a)| {
                            let id = a.id?;
                            if a.kind != "select"
                                || self.installed(id.name())
                                || self.hand.iter().any(|p| p.id == Some(id))
                            {
                                return None;
                            }
                            let b = definition(id)?.breaker?;
                            let missing = self.layers().any(|ice| {
                                ice.rezzed
                                    && matches_class(ice, b.class)
                                    && self.route_price(ice).is_none()
                            });
                            missing.then_some((self.breaker_install(a, b), i))
                        })
                        .max();
                    return best.map(|(_, i)| i).or_else(stop);
                }
                _ => {}
            }
        }
        if d.ai.iter().any(|hint| matches!(hint, Hint::SellPrograms)) {
            return menu
                .iter()
                .position(|a| {
                    if a.kind != "select" || a.unselect {
                        return false;
                    }
                    let Some(b) = rules(a).and_then(|r| r.breaker) else {
                        return true;
                    };
                    let covers = self.layers().any(|ice| {
                        ice.rezzed && matches_class(ice, b.class) && self.route_price(ice).is_none()
                    });
                    !covers || menu.iter().filter(|p| p.id == a.id && !p.unselect).count() > 1
                })
                .or_else(stop);
        }
        if matches!(d.play, [Effect::RunnerPile(RunnerPile::AddPrimarySubtypes)]) {
            return self
                .view
                .servers
                .iter()
                .filter(|site| self.visible_win(site))
                .find_map(|s| {
                    menu.iter().position(|a| {
                        a.kind == "select" && s.ice.iter().any(|p| a.card.as_ref() == Some(&p.uid))
                    })
                });
        }
        if matches!(d.run_notes.instead, Some(Instead::OrderRd(_))) {
            return answer(self.reorder_value(self.server("rd"), 1) > 0)
                .or_else(|| menu.iter().position(|a| a.kind == "select" && agenda(a)));
        }
        None
    }
}
