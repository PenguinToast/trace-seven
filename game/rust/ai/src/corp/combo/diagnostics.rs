//! A winning score based on a known operation count. Never address an
//! individual hidden card. Reprice at the irreversible quantity prompt.
use super::*;

pub(super) fn play_top(p: &impl Visible) -> bool {
    rules(p).is_some_and(|d| {
        d.play.iter().any(|e| {
            matches!(
                e,
                Effect::Corp(CorpEffect::Orders(Orders::PlayTopOperations(_)))
            )
        })
    })
}
fn shutdown(p: &impl Visible) -> bool {
    matches!(
        rules(p).and_then(|d| d.order_rule),
        Some(Rule::AmountHint(AmountHint::TrashEquipment))
    )
}
fn recycle(p: &impl Visible) -> bool {
    rules(p).is_some_and(|d| {
        d.abilities.iter().any(|a| {
            a.effects()
                .iter()
                .any(|e| matches!(e, Effect::Corp(CorpEffect::Recycle(3..))))
        })
    })
}
fn bank(p: &impl Visible) -> bool {
    rules(p).is_some_and(|d| d.play.iter().any(|e| matches!(e, Effect::Gain(_))))
}

struct Finish<'a> {
    agenda: &'a Seen,
    install: bool,
    ready: bool,
}

impl Seat<'_> {
    fn operation_finish(&self) -> Option<Finish<'_>> {
        let c = &self.view.corp;
        let list = self.own?;
        let roots = self.view.servers.iter().flat_map(|s| &s.root);
        if roots.clone().filter(|p| agenda(*p)).take(2).count() > 1 {
            return None;
        }
        let installed = roots.clone().find(|p| !p.cannot_score && agenda(*p));
        let p = installed.or_else(|| {
            self.hand.iter().find(|p| {
                agenda(*p)
                    && near_win(
                        c,
                        i64::from(printed(*p).and_then(|x| x.points).unwrap_or(0)),
                    )
            })
        })?;
        if left(p) == 0
            || left(p) > 6
            || c.points == 0
            || !near_win(c, i64::from(printed(p)?.points?))
        {
            return None;
        }
        let need = (left(p) + 1) / 2;
        let (id, total) = list.iter().find(|(id, _)| {
            definition(**id).is_some_and(|d| {
                d.ai.iter()
                    .any(|h| matches!(h, Hint::Scoring(ScoringTool::AdvanceUpTo(2))))
            })
        })?;
        let copies = i64::from(*total)
            - self
                .hand
                .iter()
                .chain(&c.other)
                .filter(|p| p.id == Some(*id))
                .count() as i64;
        if copies < need || !self.hand.iter().any(play_top) {
            return None;
        }
        let ready = c.deck > 0
            && c.deck <= 3
            && copies - c.discard.iter().filter(|p| p.id == Some(*id)).count() as i64 >= need;
        Some(Finish {
            agenda: p,
            install: installed.is_none(),
            ready,
        })
    }

    pub(super) fn diagnostics_setup(&self) -> Option<usize> {
        let c = &self.view.corp;
        let menu = &self.view.offers;
        if self.clicks >= 2
            && c.deck > 5
            && self.credits >= 5
            && let Some(i) = menu.iter().position(|a| {
                a.kind == "play" && legal(a) && matches!(tool(a), Some(ScoringTool::ArrangeTop(_)))
            })
        {
            return Some(i);
        }
        if self.memory.arranged_top == Some(self.view.turn) {
            return menu
                .iter()
                .position(|a| a.kind == "play" && play_top(a) && legal(a));
        }
        let Finish {
            agenda: p,
            install: insert,
            ready,
        } = self.operation_finish()?;
        if ready {
            if !insert {
                return menu
                    .iter()
                    .position(|a| a.kind == "play" && play_top(a) && legal(a));
            }
        } else {
            let source = self
                .view
                .servers
                .iter()
                .flat_map(|s| &s.root)
                .find(|p| recycle(*p) && !p.suppressed)?;
            if !source.rezzed {
                return self.offer("rez", source);
            }
            if self.clicks < 1 + i64::from(insert) + i64::from(c.deck > 0)
                || self.credits < 1 + i64::from(c.deck > 0)
            {
                return None;
            }
            if c.deck > 0 {
                let i = menu
                    .iter()
                    .position(|a| a.kind == "play" && shutdown(a) && legal(a))?;
                if !insert {
                    return Some(i);
                }
            } else if !insert {
                return menu.iter().position(|a| {
                    a.kind == "ability"
                        && a.card.as_ref() == Some(&source.uid)
                        && a.ability_mode == Some("shuffle")
                });
            }
        }
        menu.iter().position(|a| {
            a.kind == "play"
                && a.card.as_ref() == Some(&p.uid)
                && a.server.as_deref() == Some("new")
                && legal(a)
        })
    }

    pub(super) fn diagnostics_choice(&self, f: &Seen) -> Option<usize> {
        let menu = &self.view.offers;
        if matches!(tool(f), Some(ScoringTool::ArrangeTop(_))) && self.hand.iter().any(play_top) {
            return menu.iter().position(|a| !a.unselect && bank(a));
        }
        if play_top(f) {
            return menu
                .iter()
                .position(|a| !a.unselect && (placement(a).is_some() || bank(a)));
        }
        if !self.hand.iter().any(play_top) {
            return None;
        }
        if shutdown(f) {
            let valid = self.clicks >= 1
                && self.credits >= 1
                && self
                    .operation_finish()
                    .is_some_and(|finish| !finish.install)
                && self
                    .view
                    .servers
                    .iter()
                    .flat_map(|s| &s.root)
                    .any(|p| p.rezzed && !p.suppressed && recycle(p));
            if !valid {
                return None;
            }
            return menu
                .iter()
                .position(|a| a.amount == Some(self.view.corp.deck));
        }
        if recycle(f)
            && self.view.corp.deck == 0
            && self
                .operation_finish()
                .is_some_and(|finish| !finish.install)
        {
            return menu
                .iter()
                .position(|a| !a.unselect && placement(a).is_some());
        }
        None
    }
}
