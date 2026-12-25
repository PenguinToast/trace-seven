//! Run two policies against the same rules, typed seat observations and deals.
//! The driver sees public deck registrations, but sends each policy only its
//! own observation, authorized counts and deterministic private policy sample.
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{collections::BTreeMap, io};
use trace7_ai::List;
use trace7_rules::{
    DecisionPoint, Deck, Game, Kind, Occurrence, PrintId, observation::Observation, run,
};
mod menus;
#[cfg(feature = "typescript")]
mod native;
mod operations;
mod optional;
mod rewards;
mod stalls;

#[derive(Deserialize)]
struct Registration {
    identity: PrintId,
    format: String,
    cards: BTreeMap<String, u16>,
}

impl Registration {
    fn list(&self) -> List {
        self.cards
            .iter()
            .map(|(name, &n)| (trace7_rules::id(name).unwrap(), n))
            .collect()
    }

    fn deck(&self) -> Deck {
        let copies = self
            .cards
            .iter()
            .flat_map(|(name, &n)| std::iter::repeat_n(trace7_rules::id(name).unwrap(), n.into()))
            .collect();
        Deck {
            identity: self.identity,
            format: self.format.clone(),
            copies,
        }
    }
}

#[derive(Deserialize)]
struct Deal {
    seed: String,
    decks: [Registration; 2],
    limit: u32,
    level: u8,
    manual: bool,
    candidate: [bool; 2],
    #[cfg(feature = "typescript")]
    typescript: Option<usize>,
    #[serde(default)]
    audit: bool,
    #[serde(default)]
    print_coverage: bool,
}

#[derive(Default, Serialize)]
struct Report {
    winner: Option<&'static str>,
    decisions: u32,
    ice: u32,
    assets: u32,
    upgrades: u32,
    sabotage: usize,
    hq: usize,
    rd: usize,
    trace: String,
    error: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    audit: Option<Box<Audit>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    prints: Option<Box<[BTreeMap<&'static str, u32>; 2]>>,
}

#[derive(Default, Serialize)]
struct Audit {
    menus: menus::Audit,
    operations: operations::Audit,
    rewards: rewards::Audit,
    stalls: stalls::Audit,
}

impl Report {
    fn record(&mut self, point: &DecisionPoint) {
        for event in &point.game().activity().events {
            if let Some(audit) = &mut self.audit {
                audit.rewards.run_event(
                    point.game(),
                    &event.fact,
                    self.decisions,
                    event.origin.cause.source().map(|s| s.handle),
                );
            }
            match &event.fact {
                Occurrence::Installed { card, .. } | Occurrence::Played { card, .. } => {
                    if let Some(counts) = &mut self.prints {
                        let print = card.print;
                        let side = print.card().side as usize;
                        *counts[side].entry(print.name()).or_default() += 1;
                    }
                }
                Occurrence::Rezzed { card, .. } => match card.print.card().kind {
                    Kind::Ice => self.ice += 1,
                    Kind::Asset => self.assets += 1,
                    Kind::Upgrade => self.upgrades += 1,
                    _ => (),
                },
                Occurrence::Sabotage { hq, cards, .. } => {
                    self.sabotage += 1;
                    self.hq += hq;
                    self.rd += cards.len() - hq;
                }
                _ => (),
            }
        }
    }
}

// Policy samples must not consume the engine's RNG. Match the schedule used
// by the native throughput benchmark, including after automatic actions.
fn roll(seed: &Sha256, view: &Observation, ordinal: u32) -> Option<f64> {
    if view.psi.is_none()
        && (view.phase != "action" || view.run.is_some() || view.active != view.side)
    {
        return None;
    }
    let bytes = seed
        .clone()
        .chain_update(view.turn.to_le_bytes())
        .chain_update([view.active as u8, view.side as u8])
        .chain_update(view.psi.as_ref().map_or("action", |p| p.id.name()))
        .chain_update(ordinal.to_le_bytes())
        .finalize();
    Some(f64::from(u32::from_le_bytes(bytes[..4].try_into().unwrap())) / 4_294_967_296.0)
}

fn play(
    deal: Deal,
    report: &mut Report,
    #[cfg(feature = "typescript")] reference: &mut native::Reference,
) -> Result<(), String> {
    let lists = deal.decks.each_ref().map(Registration::list);
    let mut game = Game::recorded_deal(
        &deal.seed,
        deal.decks.each_ref().map(Registration::deck),
        None,
    )?;
    run::configure(&mut game, [deal.manual; 2]);
    game.manual_funding = [deal.manual; 2];
    run::set_smart(&mut game, !deal.manual, [!deal.manual; 2]);
    let settle = |point: DecisionPoint| {
        if deal.manual {
            Ok(point)
        } else {
            point.settle_smart().map(|(next, _)| next)
        }
    };
    let mut point = settle(DecisionPoint::new(game))?;
    #[cfg(feature = "typescript")]
    let mut journal = reference.reset(&deal, point.game())?;
    let mut old: [baseline::Memory; 2] = Default::default();
    let mut new: [trace7_ai::Memory; 2] = Default::default();
    let seed = Sha256::new()
        .chain_update(b"policy/")
        .chain_update(&deal.seed);
    let mut trace = Sha256::new();
    if deal.print_coverage {
        report.prints = Some(Box::default());
    }
    if deal.audit {
        report.audit = Some(Box::default());
    }
    for step in 1..=deal.limit {
        if point.game().is_finished() {
            break;
        }
        let mut view = point.observation()?;
        let side = view.side as usize;
        let own = Some(&lists[side]);
        let opponent = (deal.level == 2).then_some(&lists[1 - side]);
        let roll = roll(&seed, &view, point.game().decision_number());
        #[cfg(feature = "typescript")]
        let external = if deal.typescript == Some(side) {
            Some(reference.select(journal.as_mut().unwrap(), &point, roll)?)
        } else {
            None
        };
        #[cfg(not(feature = "typescript"))]
        let external = None;
        let mut reversed = None;
        let index = if let Some(index) = external {
            index
        } else if deal.candidate[side] {
            let ctx = trace7_ai::Context {
                level: deal.level,
                practice: true,
                own,
                opponent,
                roll,
            };
            if deal.audit {
                reversed = menus::reverse(&mut view, |v| {
                    trace7_ai::decide_owned(v, new[side].clone(), ctx).map(|d| d.index)
                });
            }
            let choice = trace7_ai::decide_owned(&view, std::mem::take(&mut new[side]), ctx)?;
            new[side] = choice.memory;
            choice.index
        } else {
            let ctx = baseline::Context {
                level: deal.level,
                practice: true,
                own,
                opponent,
                roll,
            };
            if deal.audit {
                reversed = menus::reverse(&mut view, |v| {
                    baseline::decide_owned(v, old[side].clone(), ctx).map(|d| d.index)
                });
            }
            let choice = baseline::decide_owned(&view, std::mem::take(&mut old[side]), ctx)?;
            old[side] = choice.memory;
            choice.index
        };
        let selection = point.menu().get(index).ok_or("selection outside menu")?;
        serde_json::to_writer(&mut trace, &(side, point.game().offer_terms(selection)))
            .map_err(|e| e.to_string())?;
        trace.update(b"\n");
        #[cfg(feature = "typescript")]
        let (actor, kind) = (view.side, view.offers[index].kind);
        if let Some(audit) = &mut report.audit {
            let seats = stalls::Seats {
                deal: &deal,
                lists: &lists,
                seed: &seed,
            };
            if let Some(other) = reversed {
                audit.menus.record(&point, &view, step, index, other);
            }
            audit.stalls.record(&point, &view, step, index, seats);
            audit.rewards.record(&point, &view, step, index);
            audit.operations.record(&point, view, step, index);
        }
        point.begin_revision(step);
        point = settle(point.play(index)?)?;
        #[cfg(feature = "typescript")]
        if let Some(journal) = &mut journal {
            journal.add(point.game(), actor, kind);
        }
        report.decisions = step;
        report.record(&point);
    }
    report.trace = format!("{:x}", trace.finalize());
    report.winner = point.game().result().map(|result| result.name());
    Ok(())
}

fn main() {
    #[cfg(feature = "typescript")]
    let mut reference = native::Reference::start().expect("starting Node");
    for line in io::stdin().lines() {
        let deal: Deal = serde_json::from_str(&line.unwrap()).unwrap();
        let mut report = Report::default();
        report.error = play(
            deal,
            &mut report,
            #[cfg(feature = "typescript")]
            &mut reference,
        )
        .err();
        println!("{}", serde_json::to_string(&report).unwrap());
    }
    #[cfg(feature = "typescript")]
    reference.finish().expect("closing Node");
}
