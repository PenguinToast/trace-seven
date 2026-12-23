//! Carry an immediate objective across payment and nested decisions. Only the
//! same visible physical source can consume it, always from a fresh legal menu.
use crate::{
    APPRENTICE, ARCHITECT, Effect, Kind, Modifier, Observation, Offer, PrintId, Seat, Seen, rules,
};
use serde::{Deserialize, Serialize};
use trace7_rules::cards::{
    ApproachOffer, Event, RunnerEffect, definition, effects,
    ice::{Budget, Defense},
    selection::Instead,
};
use trace7_rules::observation::{RunEvent, Toll};

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub(super) struct Intent {
    turn: u32,
    goal: Option<Goal>,
    boundary: Option<Boundary>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct Goal {
    source: String,
    want: Want,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
enum Want {
    Advance(String),
    Run(String),
    Install(Install),
    Tutor(PrintId),
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
struct Install {
    sacrifice: Option<String>,
    target: Option<String>,
    title: Option<PrintId>,
    finish: Option<Parameter>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
enum Parameter {
    Ice(String),
    Server(String),
    Power(i64),
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct Boundary {
    server: String,
    via: Option<String>,
    at: u64,
    choices: Vec<(String, Payment)>,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
enum Payment {
    Credits(i64),
    Clicks(i64),
    Breach,
}

fn focus(v: &Observation) -> Option<&str> {
    if v.phase != "choice"
        || v.ordering
        || v.suggested_funding.is_some()
        || v.trace.is_some()
        || v.psi.is_some()
        || v.window.is_some() && v.offers.iter().any(|o| o.early_answer)
    {
        return None;
    }
    Some(&v.focus.as_ref()?.uid)
}

fn server<'a>(v: &Observation, a: &'a Offer) -> Option<&'a str> {
    a.mode
        .as_deref()
        .or(a.server.as_deref())
        .filter(|s| v.servers.iter().any(|t| t.id == *s))
}

impl Want {
    // None means an intermediate question. Some(false) on every legal
    // option means the original plan is stale and must be abandoned.
    fn matches(&self, v: &Observation, a: &Offer) -> Option<bool> {
        if a.trigger || a.early_answer {
            return None;
        }
        let target = |uid: &String| a.card.as_ref() == Some(uid);
        match self {
            Self::Advance(card) if a.pick_purpose == Some("advance") => Some(target(card)),
            Self::Tutor(print) if a.card_pick && a.kind == "select" => Some(a.id == Some(*print)),
            Self::Run(site) if a.pick_purpose == Some("run") => server(v, a).map(|s| s == site),
            Self::Install(w) if !v.side.is_corp() => {
                if let Some(uid) = &w.sacrifice
                    && a.pick_purpose == Some("trash")
                {
                    return Some(target(uid));
                }
                if w.target.is_some() || w.title.is_some() {
                    return matches!(a.pick_purpose, Some("install" | "search"))
                        .then(|| w.target.as_ref().map_or_else(|| a.id == w.title, target));
                }
                match w.finish.as_ref()? {
                    Parameter::Ice(card)
                        if matches!(a.pick_purpose, Some("hostOnIce" | "markIce")) =>
                    {
                        Some(target(card))
                    }
                    Parameter::Server(site) => server(v, a).map(|s| s == site),
                    Parameter::Power(n) => a.amount.map(|x| x == *n),
                    _ => None,
                }
            }
            _ => None,
        }
    }
}

impl Boundary {
    fn current(&self, v: &Observation) -> bool {
        let Some(r) = &v.run else { return false };
        if self.server != r.server
            || self.via != r.source_handle
            || v.accessing.is_some()
            || v.phase == "movement"
        {
            return false;
        }
        let Some(n) = v
            .run_event_count
            .checked_sub(self.at)
            .and_then(|n| usize::try_from(n).ok())
        else {
            return false;
        };
        let Some(first) = v.run_events.len().checked_sub(n) else {
            return false;
        };
        !v.run_events[first..]
            .iter()
            .any(|e| matches!(e, RunEvent::Start { .. } | RunEvent::Redirect))
    }
    fn answer(&self, v: &Observation) -> Option<(usize, Option<usize>)> {
        let source = focus(v)?;
        let i = self.choices.iter().position(|(uid, _)| uid == source)?;
        let wanted = self.choices[i].1;
        let toll = v.offers.iter().any(|o| o.toll == Some(Toll::EndRun));
        let replaces = v
            .offers
            .iter()
            .any(|o| o.pick_purpose == Some("replace") && o.amount.is_some());
        if !toll && !replaces {
            return None;
        }
        Some((
            i,
            v.offers.iter().position(|a| {
                !a.trigger
                    && match wanted {
                        Payment::Credits(n) => {
                            toll && a.toll == Some(Toll::Pay) && a.credit_cost == n
                        }
                        Payment::Clicks(n) => {
                            toll && a.toll == Some(Toll::Spend) && a.click_cost == n
                        }
                        Payment::Breach => {
                            replaces
                                && a.pick_purpose == Some("replace")
                                && a.amount.is_none()
                                && (a.mode.as_deref() == Some("decline") || a.answer == Some(false))
                        }
                    }
            }),
        ))
    }

    // Reserve enough to pay each visible toll. Prefer expiring run credits
    // and pay with clicks before draining permanent credits.
    fn plan(s: &Seat<'_>) -> Option<Self> {
        let v = s.view;
        let run = v.run.as_ref()?;
        if s.corp() || run.no_access || run.ice_ahead > 0 {
            return None;
        }
        let site = s.server(&run.server);
        let mut clicks = s.clicks;
        let mut credits = s.credits + run.credits;
        let mut choices = Vec::new();
        for p in site.root.iter().filter(|p| p.rezzed && !p.suppressed) {
            let Some(offer) = rules(p).and_then(|d| d.approach_offer()) else {
                continue;
            };
            let (fee, spend) = match offer {
                ApproachOffer::Runner { credits, clicks } => {
                    (i64::from(credits), i64::from(clicks))
                }
                ApproachOffer::AdvancedIce(n) => (
                    i64::from(n)
                        * site
                            .ice
                            .iter()
                            .filter(|p| p.counters.advancement > 0)
                            .count() as i64,
                    0,
                ),
                ApproachOffer::Corp { .. } => continue,
            };
            let choice = if spend > 0
                && clicks >= spend
                && fee > credits - s.credits
                && (credits < fee || s.credits <= 8)
            {
                clicks -= spend;
                Payment::Clicks(spend)
            } else if credits >= fee {
                credits -= fee;
                Payment::Credits(fee)
            } else {
                return None;
            };
            if s.unproductive_toll(site, credits) {
                return None;
            }
            choices.push((p.uid.clone(), choice));
        }
        // A transfer grants tags even when taking zero. If the approach
        // toll left too few clicks to clear them, retain the HQ breach.
        if let Some(handle) = &run.source_handle
            && let Some(Instead::Transfer { tags, .. }) = run
                .source
                .and_then(definition)
                .and_then(|d| d.run_notes.instead)
            && clicks < i64::from(tags)
            && v.corp.hand_size > 0
        {
            choices.push((handle.clone(), Payment::Breach));
        }
        (!choices.is_empty()).then(|| Self {
            server: run.server.clone(),
            via: run.source_handle.clone(),
            at: v.run_event_count,
            choices,
        })
    }
}

fn prepare(s: &Seat<'_>, id: PrintId, credits: i64) -> Option<Parameter> {
    let definition = definition(id)?;
    let v = s.view;
    let current = v.run.as_ref().and_then(|r| r.ice.as_ref());
    let triggers = || effects(id, Event::Installed);
    if definition.modifiers.contains(&Modifier::HostIce)
        || triggers().any(|e| matches!(e, Effect::Runner(RunnerEffect::MarkIce)))
    {
        return v
            .servers
            .iter()
            .flat_map(|site| &site.ice)
            .rev()
            .max_by_key(|ice| {
                (
                    current.is_some_and(|p| p.uid == ice.uid),
                    ice.rezzed,
                    s.route_price(ice).is_none(),
                    s.ice_threat(ice),
                    ice.strength,
                )
            })
            .map(|p| Parameter::Ice(p.uid.clone()));
    }
    if triggers().any(|e| matches!(e, Effect::Runner(RunnerEffect::DesignateServer))) {
        let tool = Seen {
            id: Some(id),
            ..Default::default()
        };
        return v
            .servers
            .iter()
            .rev()
            .max_by_key(|site| {
                let uncovered = site
                    .ice
                    .iter()
                    .filter(|ice| {
                        ice.rezzed
                            && s.route_price(ice).is_none()
                            && s.breaker_price(&tool, ice).is_some()
                    })
                    .count();
                (
                    v.run.as_ref().is_some_and(|r| r.server == site.id),
                    uncovered,
                    s.run(&site.id, 0),
                )
            })
            .map(|site| Parameter::Server(site.id.clone()));
    }
    if let Some(terms) = definition.power_purchase
        && triggers().any(|e| matches!(e, Effect::Runner(RunnerEffect::BuyPower)))
    {
        let budget = Budget {
            credits: credits.max(0).try_into().ok()?,
            strength: id.card().strength.unwrap_or_default(),
            power: 0,
        };
        let mut ice = v
            .servers
            .iter()
            .flat_map(|site| &site.ice)
            .filter(|p| p.rezzed)
            .filter_map(|p| {
                Some(Defense {
                    rows: p.subs.len(),
                    strength: p.strength?.try_into().ok()?,
                    current: current.is_some_and(|ice| ice.uid == p.uid),
                })
            });
        return (terms.suggest)(&budget, &mut ice).map(|n| Parameter::Power(i64::from(n)));
    }
    None
}

fn program(s: &Seat<'_>, id: PrintId, bank: i64) -> Option<(i64, i64)> {
    if id.card().kind != Kind::Program {
        return None;
    }
    let price = i64::from(id.card().cost?);
    if price > bank {
        return None;
    }
    let offer = Offer {
        kind: "play",
        id: Some(id),
        credit_cost: price,
        ..Default::default()
    };
    let mut value = s.runner_play(&offer, id.card(), definition(id)?);
    if let Some(ice) = s.view.run.as_ref().and_then(|r| r.ice.as_ref())
        && s.breaker_price(
            &Seen {
                id: Some(id),
                ..Default::default()
            },
            ice,
        )
        .is_some_and(|cost| cost + price <= bank)
    {
        value += 200;
    }
    (value > 0).then_some((value, bank - price))
}

fn install(s: &Seat<'_>, a: &Offer) -> Option<Install> {
    let id = a.id?;
    let d = definition(id)?;
    let bank = s.credits + s.view.run.as_ref().map_or(0, |r| r.credits) - a.credit_cost;
    if a.kind == "play" {
        return Some(Install {
            finish: Some(prepare(s, id, bank)?),
            ..Default::default()
        });
    }
    if let Some(heap) = d.heap_install {
        let (target, print, _, credits) = s
            .view
            .runner
            .discard
            .iter()
            .rev()
            .filter_map(|p| {
                let print = p.id.filter(|&id| (heap.accepts)(id))?;
                let (value, credits) = program(s, print, bank + i64::from(heap.discount))?;
                Some((p, print, value, credits.min(bank)))
            })
            .max_by_key(|item| item.2)?;
        let sacrifice = heap.trade_hint.and_then(|_| {
            s.rig()
                .filter(|p| p.id.is_some_and(|i| i.card().kind == Kind::Program))
                .min_by_key(|p| {
                    (
                        rules(p).is_some_and(|d| d.breaker.is_some()),
                        p.counters.virus + p.counters.power,
                        p.id.and_then(|i| i.card().cost),
                    )
                })
                .map(|p| p.uid.clone())
        });
        return Some(Install {
            sacrifice,
            target: Some(target.uid.clone()),
            title: None,
            finish: prepare(s, print, credits),
        });
    }
    if s.level == ARCHITECT
        && d.abilities.iter().any(|ability| {
            ability
                .effects()
                .iter()
                .any(|e| matches!(e, Effect::Runner(RunnerEffect::SearchProgram)))
        })
    {
        // A registered list is unordered. Select a title, never a hypothetical stack handle.
        let (title, _, credits) = s
            .own?
            .iter()
            .filter_map(|(&title, &copies)| {
                let visible = s
                    .rig()
                    .chain(&s.view.hand)
                    .chain(&s.view.runner.discard)
                    .filter(|p| p.id == Some(title))
                    .count();
                if visible >= usize::from(copies) {
                    return None;
                }
                let (value, credits) = program(s, title, bank)?;
                Some((title, value, credits))
            })
            .max_by_key(|item| item.1)?;
        return Some(Install {
            title: Some(title),
            finish: prepare(s, title, credits),
            ..Default::default()
        });
    }
    None
}

impl Goal {
    fn plan(s: &Seat<'_>, a: &Offer) -> Option<Self> {
        if !matches!(a.kind, "play" | "ability") {
            return None;
        }
        let source = a.card.as_ref()?;
        let want = if s.corp() {
            Want::Advance(s.corp_target(a)?)
        } else if let Some(id) = s.breaker_tutor(a) {
            Want::Tutor(id)
        } else if !a.run_targets.is_empty() {
            // In open-list play a new destination menu is a fresh plan.
            // The event is already paid and the top of R&D may now be
            // one click away from the mandatory draw.
            if s.opponent.is_some() {
                return None;
            }
            let (site, _) = a
                .run_targets
                .iter()
                .rev()
                .map(|site| (site, s.offered_route(a, site)))
                .filter(|(_, score)| *score > 0)
                .max_by_key(|(_, score)| *score)?;
            Want::Run(site.clone())
        } else {
            Want::Install(install(s, a)?)
        };
        Some(Self {
            source: source.clone(),
            want,
        })
    }
}

impl Intent {
    pub(super) fn observe(&mut self, v: &Observation, level: u8) {
        if self.turn != v.turn || level == APPRENTICE || v.phase == "action" {
            *self = Self {
                turn: v.turn,
                ..Self::default()
            };
        }
        if self.boundary.as_ref().is_some_and(|b| !b.current(v)) {
            self.boundary = None;
        }
    }

    pub(super) fn follow(&self, v: &Observation, level: u8) -> Option<usize> {
        if level == APPRENTICE || self.turn != v.turn {
            return None;
        }
        let source = focus(v)?;
        if let Some(b) = &self.boundary
            && b.current(v)
            && let Some((_, Some(i))) = b.answer(v)
        {
            return Some(i);
        }
        let g = self.goal.as_ref().filter(|g| g.source == source)?;
        v.offers
            .iter()
            .position(|a| g.want.matches(v, a) == Some(true))
    }

    pub(super) fn remember_for(&mut self, s: &Seat<'_>, a: &Offer) {
        if s.level == APPRENTICE {
            return;
        }
        let v = s.view;
        self.turn = v.turn;
        if v.phase == "movement" && a.kind == "continue" {
            self.boundary = Boundary::plan(s);
        } else if let Some(b) = &mut self.boundary
            && let Some((i, _)) = b.answer(v)
        {
            b.choices.remove(i);
            if b.choices.is_empty() {
                self.boundary = None;
            }
        }
        if let Some(new) = Goal::plan(s, a) {
            self.goal = Some(new);
            return;
        }
        let Some(mut g) = self.goal.take() else {
            return;
        };
        if focus(v) != Some(&g.source) {
            if v.phase == "choice" || v.suggested_funding.is_some() {
                self.goal = Some(g);
            }
            return;
        }
        if matches!(g.want, Want::Install(_))
            && !v.offers.iter().any(|o| g.want.matches(v, o).is_some())
        {
            self.goal = Some(g);
            return;
        }
        if let Want::Install(w) = &mut g.want {
            if a.pick_purpose == Some("trash") && w.sacrifice.is_some() && a.card == w.sacrifice {
                w.sacrifice = None;
                self.goal = Some(g);
            } else if matches!(a.pick_purpose, Some("install" | "search"))
                && w.finish.is_some()
                && let Some(card) = &a.card
                && (w.target.as_ref() == Some(card) || w.title.is_some() && a.id == w.title)
            {
                g.source = card.clone();
                w.target = None;
                w.title = None;
                w.sacrifice = None;
                self.goal = Some(g);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Context, Memory, tests::position};
    use trace7_rules::{Side, id, observation::Run};

    fn remember(intent: &mut Intent, v: &Observation, i: usize) {
        let memory = Memory::default();
        let seat = Seat::new(
            v,
            &memory,
            Context {
                level: ARCHITECT,
                ..Default::default()
            },
        );
        intent.remember_for(&seat, &v.offers[i]);
    }

    #[test]
    fn prepared_install_follows_only_the_chosen_copy_across_funding_and_ownership_change() {
        let mut v = position(Side::Runner, "choice");
        let mut intent = Intent {
            turn: v.turn,
            goal: Some(Goal {
                source: "chip".into(),
                want: Want::Install(Install {
                    sacrifice: Some("spent".into()),
                    target: Some("second".into()),
                    title: None,
                    finish: Some(Parameter::Ice("wall".into())),
                }),
            }),
            boundary: None,
        };
        let card = |uid: &str| Seen {
            uid: uid.into(),
            ..Default::default()
        };
        let select = |uid: &str, purpose| Offer {
            kind: "select",
            pick_purpose: Some(purpose),
            id: Some(id("parasite").unwrap()),
            card: Some(uid.into()),
            ..Default::default()
        };
        v.focus = Some(card("chip"));
        v.offers = vec![select("spent", "trash")];
        assert_eq!(intent.follow(&v, 2), Some(0));
        remember(&mut intent, &v, 0);
        v.offers = vec![select("first", "install"), select("second", "install")];
        v.suggested_funding = Some(1);
        assert_eq!(intent.follow(&v, 2), None);
        remember(&mut intent, &v, 0);
        v.suggested_funding = None;
        assert_eq!(intent.follow(&v, 2), Some(1));
        remember(&mut intent, &v, 1);
        v.offers = vec![select("wall", "hostOnIce")];
        assert_eq!(intent.follow(&v, 2), None);
        v.focus = Some(card("second"));
        assert_eq!(intent.follow(&v, 2), Some(0));
        v.offers = vec![select("different", "hostOnIce")];
        assert_eq!(intent.follow(&v, 2), None);
        remember(&mut intent, &v, 0);
        assert!(intent.goal.is_none());
    }

    #[test]
    fn spending_clicks_at_approach_preserves_the_plan_for_the_breach_prompt() {
        let mut v = position(Side::Runner, "movement");
        v.corp.hand_size = 1;
        v.runner.clicks = 3;
        v.runner.credits = 5;
        v.run = Some(Run {
            server: "hq".into(),
            source: Some(id("account_siphon").unwrap()),
            source_handle: Some("event".into()),
            ..Default::default()
        });
        v.servers.push(trace7_rules::observation::Server {
            id: "hq".into(),
            root: vec![Seen {
                uid: "toll".into(),
                id: Some(id("manegarm_skunkworks").unwrap()),
                rezzed: true,
                ..Default::default()
            }],
            ..Default::default()
        });
        v.offers.push(Offer {
            kind: "continue",
            ..Default::default()
        });
        let mut intent = Intent::default();
        remember(&mut intent, &v, 0);
        v.phase = "choice";
        v.focus = Some(Seen {
            uid: "toll".into(),
            ..Default::default()
        });
        v.offers = vec![
            Offer {
                toll: Some(Toll::EndRun),
                ..Default::default()
            },
            Offer {
                toll: Some(Toll::Spend),
                click_cost: 2,
                ..Default::default()
            },
        ];
        assert_eq!(intent.follow(&v, ARCHITECT), Some(1));
        remember(&mut intent, &v, 1);
        v.runner.clicks -= 2;
        v.focus.as_mut().unwrap().uid = "event".into();
        v.offers = vec![
            Offer {
                pick_purpose: Some("replace"),
                amount: Some(0),
                ..Default::default()
            },
            Offer {
                pick_purpose: Some("replace"),
                answer: Some(false),
                ..Default::default()
            },
        ];
        assert_eq!(intent.follow(&v, ARCHITECT), Some(1));
    }

    #[test]
    fn redirected_run_may_not_spend_a_previous_runs_toll_even_back_at_the_same_site() {
        let mut v = position(Side::Runner, "choice");
        v.run = Some(Run {
            server: "hq".into(),
            source_handle: Some("event".into()),
            ..Default::default()
        });
        v.focus = Some(Seen {
            uid: "toll".into(),
            ..Default::default()
        });
        v.offers = vec![
            Offer {
                toll: Some(Toll::EndRun),
                ..Default::default()
            },
            Offer {
                toll: Some(Toll::Spend),
                click_cost: 2,
                ..Default::default()
            },
        ];
        let mut intent = Intent {
            turn: v.turn,
            goal: None,
            boundary: Some(Boundary {
                server: "hq".into(),
                via: Some("event".into()),
                at: 3,
                choices: vec![("toll".into(), Payment::Clicks(2))],
            }),
        };
        v.run_event_count = 4;
        v.run_events = vec![RunEvent::Bid];
        assert_eq!(intent.follow(&v, 2), Some(1));
        v.run.as_mut().unwrap().source_handle = Some("different".into());
        assert_eq!(intent.follow(&v, 2), None);
        v.run.as_mut().unwrap().source_handle = Some("event".into());
        v.run_events[0] = RunEvent::Redirect;
        intent.observe(&v, 2);
        assert!(intent.boundary.is_none());
    }
}
