//! Remember only the public opportunities declined by this seat at a
//! particular owner's start. A smaller offer is covered by the same pass.
use crate::{Action, Game, Phase, Piece, Result, Side, definition, priority};
use Side::{Corp, Runner};
use serde::{Deserialize, Serialize};
use trace7_cards::{Modifier, ability::PassCoverage, eligibility::RunnerTiming};

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub(crate) struct Passes([[Option<Box<Quote>>; 2]; 2]);

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct Quote {
    price: i16,
    offers: Vec<Offer>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
enum Offer {
    Ability {
        source: u64,
        print: crate::PrintId,
        index: usize,
        cost: trace7_cards::Cost,
        used: Option<u32>,
        counters: [i16; 5],
    },
    Root {
        server: String,
        source: u64,
        installed: u32,
        faceup: bool,
        advancement: i16,
        blocked: bool,
    },
    Grip(u64),
    Discount(u64, bool),
    Trigger(u64, [i16; 5]),
    Damage(u64, [i16; 5], usize),
    Funding(u64, [i16; 5], bool),
    PayHq,
    Forfeit,
    TrashInstalled,
    Score {
        blocked: bool,
        tags: u8,
        core: u8,
        bad_pub: u8,
    },
    EmptyRd,
}

/// The Runner may pass a paid installation at Corp start. A compulsory
/// draw alone does not renew the same offer before the first action. Keep
/// physical targets and counters in the checkpoint, never a rendered menu.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct ResponsePass {
    abilities: Vec<(u64, usize)>,
    targets: Vec<(u64, [i16; 5])>,
    active_corp: Vec<u64>,
    hq_after_draw: usize,
    grip: usize,
    stack: usize,
    credits: [i16; 2],
    core: u8,
    tags: u8,
    waived: bool,
}

impl ResponsePass {
    fn quote(g: &Game, actions: &[Action], before_draw: bool) -> Option<Self> {
        if g.active != Corp || !g.revealed.is_empty() || g.scored_this_turn {
            return None;
        }
        let mut abilities = Vec::new();
        for action in actions {
            match *action {
                Action::Ability { uid, index } => {
                    if !priority::smart_ability(g, uid, index, "response") {
                        continue;
                    }
                    let card = g.piece(uid)?;
                    // Only carry install opportunities with fully tracked targets.
                    definition(card.id)?.heap_install?;
                    abilities.push((card.handle, index));
                }
                Action::Continue | Action::Encounter(crate::run::Choice::Pump { .. }) => (),
                _ => return None,
            }
        }
        if abilities.is_empty() {
            return None;
        }
        abilities.sort_unstable();
        let mut targets = crate::runner::active(g)
            .chain(
                g.runner
                    .discard
                    .iter()
                    .filter(|p| p.id.card().kind == crate::Kind::Program),
            )
            .map(|p| (p.handle, counters(p)))
            .collect::<Vec<_>>();
        targets.sort_unstable();
        let mut active_corp = g.corp_sources().map(|p| p.handle).collect::<Vec<_>>();
        active_corp.sort_unstable();
        Some(Self {
            abilities,
            targets,
            active_corp,
            hq_after_draw: g.corp.hand.len() + usize::from(before_draw),
            grip: g.runner.hand.len(),
            stack: g.runner.deck.len(),
            credits: [g.corp.credits, g.runner.credits],
            core: g.runner.core,
            tags: g.runner.tags,
            waived: g.trashed_program(),
        })
    }
}

fn counters(p: &Piece) -> [i16; 5] {
    [p.advancement, p.agenda, p.credits, p.power, p.virus]
}

impl Game {
    pub(crate) fn remember_response(&mut self) {
        if self.side == Runner
            && self.active == Corp
            && matches!(self.phase, Phase::Start | Phase::Response)
        {
            let mut offers = Vec::new();
            self.paid(Runner, &mut offers);
            self.response_pass =
                ResponsePass::quote(self, &offers, self.phase == Phase::Start).map(Box::new);
        }
    }

    pub(crate) fn covered_response(&self, offers: &[Action]) -> bool {
        self.response_pass
            .as_deref()
            .is_some_and(|prior| ResponsePass::quote(self, offers, false).as_ref() == Some(prior))
    }

    fn start_offers(&self) -> Option<Vec<Action>> {
        if self.phase != Phase::Start
            || self.winner.is_some()
            || self.funding.is_some()
            || !self.smart_start()
        {
            return None;
        }
        let mut paid = Vec::new();
        self.paid(self.side, &mut paid);
        priority::smart_stop(self, self.side, "start-window", &paid).then_some(paid)
    }

    pub fn can_keep_turn_pass(&self) -> bool {
        self.start_quote().is_some()
    }

    pub fn keep_turn_pass(&mut self) -> Result<()> {
        let quote = self.start_quote().ok_or("This turn pass cannot be kept")?;
        self.turn_passes.0[self.side as usize][self.active as usize] = Some(Box::new(quote));
        Ok(())
    }

    pub fn forget_turn_pass(&mut self, side: Side, owner: Side) -> Result<()> {
        self.turn_passes.0[side as usize][owner as usize]
            .take()
            .ok_or("No saved turn pass")?;
        Ok(())
    }

    pub fn kept_turns(&self, seat: Side) -> Vec<&'static str> {
        if self.winner.is_some() {
            return Vec::new();
        }
        [Corp, Runner]
            .into_iter()
            .filter(|&owner| self.turn_passes.0[seat as usize][owner as usize].is_some())
            .map(Side::name)
            .collect()
    }

    pub(crate) fn kept_start(&self) -> bool {
        if self.phase != Phase::Start || self.start_interrupted {
            return false;
        }
        let Some(saved) = &self.turn_passes.0[self.side as usize][self.active as usize] else {
            return false;
        };
        self.start_quote().is_some_and(|now| {
            now.price <= saved.price && now.offers.iter().all(|o| saved.offers.contains(o))
        })
    }

    fn start_quote(&self) -> Option<Quote> {
        let mut offers = Vec::new();
        let mut installs = false;
        for action in self.start_offers()? {
            match action {
                Action::Ability { uid, index } => {
                    if !priority::smart_ability(self, uid, index, "start-window") {
                        continue;
                    }
                    let p = self.piece(uid)?;
                    let ability = definition(p.id)?.abilities.get(index)?;
                    match ability.pass_coverage? {
                        PassCoverage::Counters => (),
                        PassCoverage::StackInstall => installs = true,
                        PassCoverage::BeforeDraw => {
                            // A pre-draw setup needs a stack mutation counter.
                            // Leave it manual if its targets can change unseen.
                            if self.active == Runner && self.stack_read("start-window") {
                                return None;
                            }
                        }
                    }
                    offers.push(Offer::Ability {
                        source: p.handle,
                        print: p.id,
                        index,
                        cost: ability.cost,
                        used: p.used,
                        counters: counters(p),
                    });
                }
                Action::Rez { .. }
                | Action::Score(_)
                | Action::Encounter(crate::run::Choice::Pump { .. }) => (),
                _ => return None,
            }
        }

        let mut price = 0;
        if self.side == Corp {
            price = self.root_opportunities(&mut offers)?;
        } else if self.active == Corp {
            for p in self.servers.iter().flat_map(|s| &s.root) {
                if priority::threatens_damage(self, p) {
                    offers.push(Offer::Damage(p.handle, counters(p), self.runner.hand.len()));
                }
            }
        }
        let roots = offers.iter().any(|o| matches!(o, Offer::Root { .. }));
        let used = self.runner_state.installed_program == Some(self.serial);
        for p in std::iter::once(&self.runner.identity).chain(self.rig.iter().filter(|p| p.faceup))
        {
            let rule = definition(p.id)?;
            let before_purge = rule.timing.purge_at_start.is_some_and(|check| {
                let rezzed = p
                    .host
                    .and_then(|uid| self.piece(uid))
                    .is_some_and(|h| h.rezzed);
                check(self.viruses(p), rezzed)
            });
            if self.active == Runner
                && (before_purge || self.side == Runner && priority::charge_before(self, p))
            {
                offers.push(Offer::Trigger(p.handle, counters(p)));
            }
            for modifier in rule.modifiers {
                match modifier {
                    Modifier::FirstProgramDiscount(_) if installs => {
                        offers.push(Offer::Discount(p.handle, used))
                    }
                    Modifier::FirstHardwareOrProgramDiscount(_) if installs => {
                        offers.push(Offer::Discount(
                            p.handle,
                            used || self.runner_state.installed_hardware == Some(self.serial),
                        ))
                    }
                    Modifier::IceRezTax(_) if roots => offers.push(Offer::Funding(
                        p.handle,
                        counters(p),
                        self.stats().threat >= 4,
                    )),
                    _ => (),
                }
            }
        }
        (!offers.is_empty()).then_some(Quote { price, offers })
    }

    // Never compare private legal rezzes or scores. Use the same public
    // slots, price thresholds and scoring restrictions for every print.
    fn root_opportunities(&self, offers: &mut Vec<Offer>) -> Option<i16> {
        let mut price = 0;
        let mut slots = false;
        for site in &self.servers {
            for p in site.root.iter().filter(|p| !p.rezzed) {
                slots = true;
                offers.push(Offer::Root {
                    server: site.id.clone(),
                    source: p.handle,
                    installed: p.installed,
                    faceup: p.faceup,
                    advancement: p.advancement,
                    blocked: p.cannot_score == Some(self.serial),
                });
                if self.active == Corp
                    && usize::try_from(p.advancement).is_ok_and(|n| n >= self.runner.hand.len())
                {
                    offers.push(Offer::Grip(p.handle));
                }
            }
        }
        if slots {
            let pool =
                trace7_catalog::Scope::solo(self.pool_version, &self.formats[0], &self.formats[1])
                    .ok()?;
            price = self.corp.credits.clamp(0, pool.root_price());
            if self.corp.hand.len() >= 3 {
                offers.push(Offer::PayHq);
            }
            if !self.corp.scored.is_empty() {
                offers.push(Offer::Forfeit);
            }
            if self.active == Corp {
                if self
                    .servers
                    .iter()
                    .map(|s| s.root.len() + s.ice.len())
                    .sum::<usize>()
                    > 1
                {
                    offers.push(Offer::TrashInstalled);
                }
                offers.push(Offer::Score {
                    blocked: self.scoring_blocked,
                    tags: self.runner.tags,
                    core: self.runner.core,
                    bad_pub: self.bad_pub,
                });
            }
        }
        if self.active == Corp && self.corp.deck.is_empty() {
            offers.push(Offer::EmptyRd);
        }
        Some(price)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Uid;
    use crate::priority::{Decision, Mode, policy};
    use crate::test_support::{install, restore, table};

    fn opening() -> Game {
        let mut g = table();
        g.manual_windows = [false; 2];
        g.begin_turn(Corp).unwrap();
        g
    }

    fn hidden(g: &mut Game, print: &str) -> Uid {
        let uid = install(g, print);
        g.piece_mut(uid).unwrap().rezzed = false;
        uid
    }

    #[test]
    fn a_pass_is_private_to_the_seat_and_turn_owner_and_never_skips_the_draw() {
        let mut g = opening();
        hidden(&mut g, "nico_campaign");
        install(&mut g, "self_modifying_code");
        // A paid window may contain secondary breaker offers. They do not
        // renew the stack search or justify a keep button on their own.
        install(&mut g, "cleaver");
        for seat in [Corp, Runner] {
            assert_eq!(g.side, seat);
            g.keep_turn_pass().unwrap();
            assert_eq!(g.kept_turns(seat), ["corp"]);
            g.apply(Action::Continue).unwrap();
        }
        let mut g = restore(&g);
        let hand = g.corp.hand.len();
        g.begin_turn(Corp).unwrap();
        for _ in 0..2 {
            let menu = g.actions();
            let Decision::Pass(pass) = policy(&g, &menu, Mode::Smart, true) else {
                panic!("renewed unchanged start")
            };
            g.apply(menu[pass].clone()).unwrap();
        }
        assert_eq!(g.corp.hand.len(), hand + 1);
        assert!(!g.can_keep_turn_pass());
        g.begin_turn(Runner).unwrap();
        assert!(!g.kept_start());
        g.keep_turn_pass().unwrap();
        assert_eq!(g.kept_turns(Runner), ["corp", "runner"]);
        g.forget_turn_pass(Runner, Corp).unwrap();
        assert!(g.forget_turn_pass(Runner, Corp).is_err());
        assert_eq!(g.kept_turns(Runner), ["runner"]);
        assert_eq!(g.kept_turns(Corp), ["corp"]);
    }

    #[test]
    fn hidden_slots_reopen_identically_for_new_prices_and_grip_thresholds() {
        let mut passes = Vec::new();
        for print in ["nico_campaign", "offworld_office"] {
            let mut g = opening();
            let uid = hidden(&mut g, print);
            g.piece_mut(uid).unwrap().advancement = 3;
            g.corp.credits = 0;
            g.keep_turn_pass().unwrap();
            passes.push(g.turn_passes.clone());
            g.corp.credits = 2;
            assert!(!g.kept_start());
            g.keep_turn_pass().unwrap();
            g.corp.credits = 1;
            assert!(g.kept_start());
            g.runner.hand.truncate(4);
            assert!(g.kept_start());
            g.runner.hand.truncate(3);
            assert!(!g.kept_start());
            g.keep_turn_pass().unwrap();
            g.bad_pub += 1;
            assert!(!g.kept_start());
            g.bad_pub -= 1;
            let slot = hidden(&mut g, "offworld_office");
            assert!(!g.kept_start());
            g.detach(slot).unwrap();
            assert!(g.kept_start());
        }
        assert_eq!(passes[0], passes[1]);
    }

    #[test]
    fn manual_timing_and_intervention_do_not_erase_or_exercise_a_saved_pass() {
        let mut g = opening();
        assert!(g.keep_turn_pass().is_err());
        let uid = hidden(&mut g, "nico_campaign");
        install(&mut g, "self_modifying_code");
        g.side = Runner;
        g.keep_turn_pass().unwrap();
        g.set_start_smart([true, false]);
        assert!(!g.kept_start());
        assert!(g.keep_turn_pass().is_err());
        g.set_start_smart([true, true]);
        assert!(g.kept_start());
        g.side = Corp;
        let rez = g
            .actions()
            .into_iter()
            .find(|a| matches!(a, Action::Rez { uid: source, .. } if *source == uid))
            .unwrap();
        g.apply(rez).unwrap();
        g.apply(Action::Continue).unwrap();
        assert_eq!(g.side, Runner);
        assert!(!g.kept_start());
        assert_eq!(g.kept_turns(Runner), ["corp"]);
    }

    #[test]
    fn public_damage_threats_refresh_the_pass_without_answering_the_trigger() {
        let mut g = opening();
        hidden(&mut g, "nico_campaign");
        install(&mut g, "self_modifying_code");
        g.side = Runner;
        g.keep_turn_pass().unwrap();
        let threat = install(&mut g, "clearinghouse");
        g.piece_mut(threat).unwrap().advancement = 1;
        assert!(!g.kept_start());
        g.keep_turn_pass().unwrap();
        g.runner.hand.pop();
        assert!(!g.kept_start());
        g.keep_turn_pass().unwrap();
        g.side = Corp;
        g.keep_turn_pass().unwrap();
        for _ in 0..2 {
            let menu = g.actions();
            let Decision::Pass(pass) = policy(&g, &menu, Mode::Smart, true) else {
                panic!("changed paid offer")
            };
            g.apply(menu[pass].clone()).unwrap();
        }
        assert_eq!(g.phase, Phase::Choice);
        assert_eq!(g.prompt.unwrap().source, threat);
        assert!(g.actions().contains(&Action::Answer(false)));
    }

    #[test]
    fn a_rezzed_host_renews_priority_when_the_next_virus_will_derez_it() {
        let mut g = opening();
        g.begin_turn(Runner).unwrap();
        install(&mut g, "self_modifying_code");
        let host = install(&mut g, "palisade");
        let virus = install(&mut g, "tranquilizer");
        let p = g.piece_mut(virus).unwrap();
        p.host = Some(host);
        p.virus = 1;
        g.keep_turn_pass().unwrap();
        g.piece_mut(virus).unwrap().virus = 2;
        assert!(!g.kept_start());
        g.piece_mut(host).unwrap().rezzed = false;
        assert!(g.kept_start());
    }

    #[test]
    fn stack_search_only_reopens_for_new_opportunities_or_cost_changes() {
        let mut g = opening();
        g.side = Runner;
        install(&mut g, "cleaver");
        assert!(!g.can_keep_turn_pass());
        let search = install(&mut g, "self_modifying_code");
        g.keep_turn_pass().unwrap();
        g.draw(Runner, 1).unwrap();
        hidden(&mut g, "nico_campaign");
        g.runner.credits = 2;
        assert!(g.kept_start());
        g.piece_mut(search).unwrap().power = 1;
        assert!(!g.kept_start());
        g.keep_turn_pass().unwrap();
        install(&mut g, "dzmz_optimizer");
        assert!(!g.kept_start());
        g.keep_turn_pass().unwrap();
        g.runner_state.installed_program = Some(g.serial);
        assert!(!g.kept_start());
    }
}
