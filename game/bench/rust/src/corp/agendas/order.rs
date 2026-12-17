//! Manual Corp timing. Freeze each source at scoring, before any ability
//! installs another copy or moves cards around. Resolve the live source at
//! its current position. A fresh install never joins a pending order.
use super::*;

#[derive(Clone, Copy, Debug)]
enum Source {
    Printed(usize, bool),
    Salvo(usize),
    Identity,
    Root(u32),
}

#[derive(Clone, Debug)]
pub(super) struct Queue {
    id: CardId,
    pending: Vec<Source>,
}

#[derive(Clone, Copy, Debug)]
pub(super) enum Question {
    Order,
    Salvo(usize),
    Malapert(Site, bool),
}

fn live(g: &Game, instance: u32) -> Option<Site> {
    roots::rewards::listeners(g)
        .find(|(_, p)| p.instance == instance)
        .map(|(site, _)| site)
}

pub(in crate::corp) fn collect(
    g: &mut Game,
    server: &str,
    id: CardId,
    intrinsic: Option<bool>,
    phat: bool,
    issuaq: bool,
) -> Result<bool, &'static str> {
    let identity = card(g.identities[0]).id.as_str();
    let mut pending = Vec::new();
    for (site, p) in roots::sources(g) {
        let applies = match card(p.id).id.as_str() {
            "phat_gioan_baotixita" => phat,
            "djupstad_grid" | "malapert_data_vault" | "tucana" => site.0 == server,
            "magistrate_revontulet" | "the_powers_that_be" | "vera_ivanovna_shuyskaya" => true,
            _ => false,
        };
        if applies {
            pending.push(Source::Root(p.instance));
        }
    }
    for (i, &agenda) in g.scored[0].iter().enumerate() {
        if card(agenda).id == "salvo_testing" {
            pending.push(Source::Salvo(i));
        }
    }
    // Ordinary single-source scores already have a direct resolution; retain
    // the shared steal/score handling for power-counter-only trigger queues.
    if pending.is_empty()
        && identity != "poetri_luxury_brands_all_the_rage"
        && !issuaq
        && (g.servers.power_triggers.is_empty() || identity != "haas_bioroid_precision_design")
    {
        return Ok(false);
    }
    if !g.servers.power_triggers.is_empty() {
        let power = std::mem::take(&mut g.servers.power_triggers);
        for n in power {
            pending.push(Source::Root(n));
        }
        let instances: Vec<_> = roots::rewards::listeners(g)
            .map(|(_, p)| p.instance)
            .collect();
        pending.sort_by_key(|s| match s {
            Source::Root(n) => instances.iter().position(|i| i == n).unwrap_or(usize::MAX),
            _ => usize::MAX,
        });
    }
    if issuaq
        || matches!(
            identity,
            "haas_bioroid_precision_design" | "poetri_luxury_brands_all_the_rage"
        )
    {
        pending.insert(0, Source::Identity);
    }
    if let Some(effect) = intrinsic {
        pending.insert(0, Source::Printed(g.scored[0].len() - 1, effect));
    }
    g.identity.agendas.queue = Some(Queue { id, pending });
    next(g)?;
    Ok(true)
}

fn prompt(g: &mut Game, id: CardId, q: Question) {
    g.servers.agenda = Some((id, g.phase));
    g.phase = Phase::Agenda;
    g.side = Side::Corp;
    g.identity.agendas.question = Some(q);
}

pub(super) fn next(g: &mut Game) -> Result<(), &'static str> {
    let mut queue = g
        .identity
        .agendas
        .queue
        .take()
        .ok_or("Missing score order")?;
    queue.pending.retain(|&q| match q {
        Source::Root(n) => live(g, n).is_some(),
        _ => true,
    });
    if queue.pending.is_empty() {
        return crate::rig::companions::after_score(g);
    }
    let ask = queue.pending.len() > 1;
    let id = queue.id;
    g.identity.agendas.queue = Some(queue);
    if ask {
        prompt(g, id, Question::Order);
        return Ok(());
    }
    fire(g, 0)
}

fn fire(g: &mut Game, index: usize) -> Result<(), &'static str> {
    let queue = g
        .identity
        .agendas
        .queue
        .as_mut()
        .ok_or("Missing score order")?;
    let id = queue.id;
    match queue.pending.remove(index) {
        Source::Printed(_, effect) => return resolve_scored(g, id, effect),
        Source::Salvo(i) => {
            prompt(g, id, Question::Salvo(i));
            return Ok(());
        }
        Source::Identity => match card(g.identities[0]).id.as_str() {
            "haas_bioroid_precision_design" => return crate::identity::recover(g),
            "poetri_luxury_brands_all_the_rage" => return install(g, id, Pick::Top(None)),
            "issuaq_adaptics_sustaining_diversity" => {
                g.identity.power += 1;
                g.goals[0] -= 1;
                if g.points[0] >= i16::from(g.goals[0]) {
                    g.phase = Phase::Finished;
                    g.winner = Some(Side::Corp);
                    g.reason = Some("points");
                    return Ok(());
                }
            }
            _ => return Err("Unknown score identity"),
        },
        Source::Root(n) => {
            let site = live(g, n).ok_or("Missing live score trigger")?;
            match card(g.servers.get(site).unwrap().id).id.as_str() {
                "lamplighter" => roots::rewards::lamplighter(g, site)?,
                "phat_gioan_baotixita" => return roots::phat(g, None, 0),
                "perfect_recall" | "the_red_room" => {
                    let p = g.servers.get_mut(site).unwrap();
                    p.power = p
                        .power
                        .checked_add(1)
                        .ok_or("Too many agenda power counters")?;
                }
                "djupstad_grid" => {
                    if crate::encounter::take(
                        g,
                        1,
                        true,
                        Side::Corp,
                        crate::encounter::Resume::Score(g.phase),
                    )? {
                        return Ok(());
                    }
                }
                "magistrate_revontulet" => g.credits[1] = (g.credits[1] - 3).max(0),
                "vera_ivanovna_shuyskaya" if !g.deal.runner.hand.is_empty() => {
                    roots::vera_score(g, site);
                    return Ok(());
                }
                "vera_ivanovna_shuyskaya" => {}
                "the_powers_that_be" => return install(g, id, Pick::Powers(site, None)),
                "tucana" => {
                    research::offer(g, id, Some(research::Tucana::Root(site)));
                    return Ok(());
                }
                "malapert_data_vault" => {
                    if !g.deal.corp.deck.is_empty() {
                        prompt(g, id, Question::Malapert(site, false));
                        return Ok(());
                    }
                }
                _ => return Err("Unknown score trigger"),
            }
        }
    }
    next(g)
}

fn install(g: &mut Game, id: CardId, pick: Pick) -> Result<(), &'static str> {
    let mut options = Vec::new();
    pick.choices(g, &mut options);
    if options.len() <= 1 {
        return next(g);
    }
    g.identity.agendas.install = Some(pick);
    g.servers.agenda = Some((id, g.phase));
    g.phase = Phase::Agenda;
    g.side = Side::Corp;
    Ok(())
}

impl Question {
    pub(super) fn focus(self, g: &Game) -> Value {
        match self {
            Self::Order => Value::Null,
            Self::Salvo(i) => {
                let c = card(g.scored[0][i]);
                json!({"id": c.id,"advancement": c.advancement})
            }
            Self::Malapert(site, _) => g
                .servers
                .get(site)
                .unwrap()
                .projection(true, Some(Side::Corp)),
        }
    }
    pub(super) fn options(self, g: &Game, out: &mut Vec<Action>) {
        let choice = Action {
            kind: "choice",
            ..Default::default()
        };
        match self {
            Self::Salvo(_) => out.extend([true, false].map(|yes| Action {
                answer: Some(yes),
                ..choice
            })),
            Self::Order => {
                let queue = g.identity.agendas.queue.as_ref().unwrap();
                for source in &queue.pending {
                    let mut a = Action {
                        purpose: Some("order"),
                        trigger: Some("score"),
                        ..choice
                    };
                    match *source {
                        Source::Identity => a.id = Some(g.identities[0]),
                        Source::Printed(i, _) | Source::Salvo(i) => {
                            a.id = Some(g.scored[0][i]);
                            a.corp_score = Some(i);
                        }
                        Source::Root(n) => {
                            let site = live(g, n).unwrap();
                            a.site = Some(site);
                            a.id = Some(g.servers.get(site).unwrap().id);
                        }
                    }
                    out.push(a);
                }
            }
            Self::Malapert(_, false) => out.extend([true, false].map(|answer| Action {
                answer: Some(answer),
                ..choice
            })),
            Self::Malapert(_, true) => {
                let start = out.len();
                for (i, &t) in g.deal.corp.deck.iter().enumerate() {
                    if card(t).kind != Kind::Agenda {
                        out.push(Action {
                            kind: "select",
                            id: Some(t),
                            stack_slot: Some(i),
                            ..choice
                        });
                    }
                }
                out[start..].sort_by_key(|a| a.id);
                out.push(Action {
                    mode: Some("decline"),
                    ..choice
                });
            }
        }
    }
    pub(super) fn answer(
        self,
        g: &mut Game,
        a: Action,
        i: usize,
        resume: Phase,
    ) -> Result<(), &'static str> {
        let (id, _) = g.servers.agenda.take().unwrap();
        g.phase = resume;
        match self {
            Self::Order => return fire(g, i),
            Self::Salvo(_) => {
                if a.answer == Some(true)
                    && crate::encounter::take(
                        g,
                        1,
                        true,
                        Side::Corp,
                        crate::encounter::Resume::Score(resume),
                    )?
                {
                    return Ok(());
                }
            }
            Self::Malapert(site, false) => {
                if a.answer == Some(true) {
                    if g.deal
                        .corp
                        .deck
                        .iter()
                        .any(|&t| card(t).kind != Kind::Agenda)
                    {
                        prompt(g, id, Self::Malapert(site, true));
                        return Ok(());
                    }
                    shuffle(g);
                }
            }
            Self::Malapert(_, true) => {
                if let Some(slot) = a.stack_slot {
                    if card(g.identities[0]).id == "hyoubu_institute_absolute_clarity" {
                        return Err("Unsupported Hyoubu reveal on score");
                    }
                    let t = g.deal.corp.deck.remove(slot);
                    g.deal.corp.hand.push(t);
                }
                shuffle(g);
            }
        }
        next(g)
    }
}
