//! Remember only the public opportunities declined by this seat at a
//! particular owner's start. A smaller offer is covered by the same pass.
use crate::{Action, Game, Phase, Piece, Result, Side, definition, priority};
use Side::{Corp, Runner};
use serde::{Deserialize, Serialize};
use trace7_cards::{
    Modifier,
    ability::PassCoverage,
    eligibility::{PaidWindow, RunnerTiming},
};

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
    PayHq, // Older saved passes recorded only a single HQ threshold.
    Forfeit,
    TrashInstalled,
    Score {
        blocked: bool,
        tags: u16,
        core: u8,
        bad_pub: u8,
    },
    EmptyRd,
    Stack(u32),
    Heap(u64),
    ProgramTrade(u64, bool),
    RootRez(u8),
}

impl Offer {
    fn ability(p: &Piece, text: crate::terms::PrintedAbility) -> Self {
        Self::Ability {
            source: p.handle,
            print: text.print,
            index: text.ability.id,
            cost: text.ability.cost,
            used: p.used,
            counters: counters(p),
        }
    }
}

mod corp;
pub(crate) use corp::CorpResponse;
mod response;
pub(crate) use response::ResponsePass;

fn counters(p: &Piece) -> [i16; 5] {
    [p.advancement, p.agenda, p.credits, p.power, p.virus]
}

impl Game {
    fn start_offers(&self) -> Option<Vec<Action>> {
        if self.phase != Phase::Start
            || self.is_finished()
            || self.funding.is_some()
            || !self.smart_start()
        {
            return None;
        }
        let mut paid = Vec::new();
        self.paid(self.side, &mut paid);
        priority::smart_stop(self, self.side, PaidWindow::Start, &paid).then_some(paid)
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
        if self.is_finished() {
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
                    if !priority::smart_ability(self, uid, index, PaidWindow::Start) {
                        continue;
                    }
                    let p = self.piece(uid)?;
                    let text = self.printed_ability(p, index)?;
                    match text.ability.pass_coverage? {
                        PassCoverage::Counters => (),
                        PassCoverage::StackInstall => installs = true,
                        // Neither is covered by a persistent turn pass.
                        PassCoverage::HostedInstall
                        | PassCoverage::TagRemoval
                        | PassCoverage::EmergencyCredits => return None,
                        PassCoverage::TopInstall => {
                            installs = true;
                            offers.push(Offer::Stack(self.runner_state.stack.changes));
                        }
                        PassCoverage::ProgramTrade => {
                            installs = true;
                            offers.push(Offer::ProgramTrade(p.handle, self.trashed_program()));
                        }
                        PassCoverage::BeforeDraw => {
                            if self.active == Runner && self.stack_read(PaidWindow::Start) {
                                offers.push(Offer::Stack(self.runner_state.stack.changes));
                                offers.extend(
                                    self.runner.discard.iter().map(|p| Offer::Heap(p.handle)),
                                );
                            }
                        }
                    }
                    offers.push(Offer::ability(p, text));
                }
                Action::Rez { .. } | Action::Score(_) => (),
                Action::Encounter(c)
                    if !priority::smart_interaction(self, c, PaidWindow::Start) => {}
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
        let used = self.runner_state.this_turn.installed_program == Some(self.serial);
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
                            used || self.runner_state.this_turn.installed_hardware
                                == Some(self.serial),
                        ))
                    }
                    Modifier::IceRezTax(_) if roots => {
                        offers.push(Offer::Funding(p.handle, counters(p), self.threat() >= 4))
                    }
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
                    blocked: self.cannot_score(p.uid),
                });
                if self.active == Corp
                    && usize::try_from(p.advancement).is_ok_and(|n| n >= self.runner.hand.len())
                {
                    offers.push(Offer::Grip(p.handle));
                }
            }
        }
        if slots {
            let pool = self.pool_scope().ok()?;
            if let Some((available, _)) = self.root_rez_hq() {
                price = self.corp.credits.clamp(0, pool.root_price());
                offers.push(Offer::RootRez(0));
                for &(id, required) in trace7_cards::rez::root_hq_costs() {
                    if pool.has(id) && available >= usize::from(required) {
                        offers.push(Offer::RootRez(required));
                    }
                }
                if self.corp.can_forfeit() {
                    offers.push(Offer::Forfeit);
                }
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
                    blocked: self.scoring_blocked(),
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
    fn a_pass_follows_the_physical_target_regardless_of_labels_or_menu_order() {
        // tests/engine/recovery.test.ts. The native quote has no presentation
        // input. The two physical targets even share the same print and price.
        let mut g = opening();
        let host = install(&mut g, "madani");
        let code = install(&mut g, "self_modifying_code");
        for _ in 0..2 {
            let mut card = g.create_copy(crate::id("datasucker").unwrap()).unwrap();
            card.host = Some(host);
            card.faceup = true;
            g.hosted.push(card);
        }
        let other = g.hosted.pop().unwrap();
        g.side = Runner;
        assert!(priority::smart_ability(&g, host, 1, PaidWindow::Response));
        let a = Action::Ability {
            uid: host,
            index: 1,
        };
        let b = Action::Ability {
            uid: code,
            index: 0,
        };
        let original = ResponsePass::quote(&g, &[a.clone(), b.clone()], false).unwrap();
        let reversed = [b, a];
        assert_eq!(
            ResponsePass::quote(&g, &reversed, false),
            Some(original.clone())
        );
        g.hosted[0] = other;
        let changed = ResponsePass::quote(&g, &reversed, false).unwrap();
        assert_ne!(changed, original);
    }

    #[test]
    fn install_pass_survives_source_reordering_until_public_counters_change() {
        let mut g = opening();
        let code = install(&mut g, "self_modifying_code");
        install(&mut g, "self_modifying_code");
        install(&mut g, "nico_campaign");
        install(&mut g, "daily_business_show");
        g.side = Runner;
        let mut options = Vec::new();
        g.paid(Runner, &mut options);
        let context = ResponsePass::quote(&g, &options, false).unwrap();
        g.remember_response();
        let mut g = restore(&g);
        let draw = g.corp.deck.remove(0);
        g.corp.hand.push(draw);
        assert!(g.covered_response(&options));
        g.rig.reverse();
        g.server_mut("hq").unwrap().root.reverse();
        options.reverse();
        assert!(g.covered_response(&options));
        assert_eq!(
            ResponsePass::quote(&g, &options, false),
            g.response_pass.as_deref().cloned()
        );
        let drawn = g.corp.hand.pop().unwrap();
        g.corp.deck.insert(0, drawn);
        assert_eq!(
            ResponsePass::quote(&g, &options, false),
            Some(context.clone())
        );
        g.piece_mut(code).unwrap().power = 1;
        assert_ne!(ResponsePass::quote(&g, &options, false), Some(context));
        let draw = g.corp.deck.remove(0);
        g.corp.hand.push(draw);
        assert!(!g.covered_response(&options));
    }

    #[test]
    fn a_pass_is_private_to_the_seat_and_turn_owner_and_never_skips_the_draw() {
        use crate::{DecisionPoint, DecisionSelection};
        let mut g = opening();
        hidden(&mut g, "nico_campaign");
        install(&mut g, "self_modifying_code");
        // A paid window may contain secondary breaker offers. They do not
        // renew the stack search or justify a keep button on their own.
        install(&mut g, "cleaver");
        for seat in [Corp, Runner] {
            assert_eq!(g.side, seat);
            let mut point = DecisionPoint::new(g);
            let pass = point
                .menu()
                .iter()
                .position(|a| *a == Action::Continue)
                .unwrap();
            let paid = point
                .menu()
                .iter()
                .position(|a| *a != Action::Continue)
                .unwrap();
            assert!(point.select(paid, DecisionSelection::KeepPass).is_err());
            assert!(point.game().kept_turns(seat).is_empty());
            point.select(pass, DecisionSelection::KeepPass).unwrap();
            g = point.into_game();
            assert_eq!(g.kept_turns(seat), ["corp"]);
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
        g.apply(Action::Answer(false)).unwrap();
        let mut g = restore(&g);
        g.begin_turn(Corp).unwrap();
        assert_eq!(g.kept_turns(Corp), ["corp"]);
        for _ in 0..2 {
            let menu = g.actions();
            let Decision::Pass(pass) = policy(&g, &menu, Mode::Smart, true) else {
                panic!("unchanged paid priority must not renew");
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
    fn a_pass_remembers_counter_balances_across_restore_and_never_changes_legality() {
        let mut g = opening();
        let uid = install(&mut g, "self_modifying_code");
        g.side = Runner;
        let p = g.piece_mut(uid).unwrap();
        p.virus = 1;
        p.power = 2;
        let legal = g.actions();
        g.keep_turn_pass().unwrap();
        let mut g = restore(&g);
        assert_eq!(legal, g.actions());
        assert!(g.kept_start());
        let p = g.piece_mut(uid).unwrap();
        p.power = 2;
        p.virus = 1;
        assert!(g.kept_start());
        g.piece_mut(uid).unwrap().virus += 1;
        assert!(!g.kept_start());
        assert_eq!(g.kept_turns(Runner), ["corp"]);
    }

    #[test]
    fn a_top_install_renews_after_shuffle_disclosure_first_use_or_added_opportunities() {
        let mut g = opening();
        let tool = install(&mut g, "prognostic_q_loop");
        g.side = Runner;
        g.keep_turn_pass().unwrap();
        for change in [
            "shuffle",
            "draw-return",
            "use",
            "ability",
            "damage",
            "disclose",
        ] {
            let mut g = restore(&g);
            assert!(g.kept_start());
            match change {
                "shuffle" => g.shuffle(Runner),
                "draw-return" => {
                    let top = g.runner.deck[0].uid;
                    g.draw(Runner, 1).unwrap();
                    g.hand_to_deck(top, true).unwrap();
                }
                "use" => g.piece_mut(tool).unwrap().used = Some(g.serial),
                "ability" => {
                    install(&mut g, "self_modifying_code");
                }
                "damage" => {
                    install(&mut g, "reaper_function");
                }
                _ => g.reveal_top(Runner, Runner, 1),
            }
            assert!(!g.kept_start(), "{change}");
            assert_eq!(g.kept_turns(Runner), ["corp"]);
            if change == "disclose" {
                g.keep_turn_pass().unwrap();
                g.reveal_top(Runner, Runner, 1);
                assert!(g.kept_start());
            }
        }
    }

    #[test]
    fn a_heap_trade_pass_covers_new_programs_but_never_a_waived_sacrifice() {
        let mut g = opening();
        install(&mut g, "simulchip");
        install(&mut g, "rezeki");
        g.side = Runner;
        g.keep_turn_pass().unwrap();
        let mut g = restore(&g);
        for print in ["conduit", "leech"] {
            let mut p = g.runner.deck.pop().unwrap();
            p.id = crate::id(print).unwrap();
            g.runner.discard.push(p);
            assert!(g.kept_start());
        }
        install(&mut g, "unity");
        assert!(g.kept_start());
        g.runner_state.this_turn.trashed_program = true;
        assert!(!g.kept_start());
        assert_eq!(g.kept_turns(Runner), ["corp"]);
    }

    #[test]
    fn public_hq_thresholds_reopen_a_start_pass_without_identifying_the_hidden_root() {
        for print in ["nico_campaign", "plutus", "offworld_office"] {
            let mut g = opening();
            g.formats = ["unlimited".into(), "unlimited".into()];
            let uid = hidden(&mut g, print);
            let mut current = g.runner.hand.pop().unwrap();
            current.id = crate::id("hacktivist_meeting").unwrap();
            let source = current.uid;
            current.faceup = true;
            g.runner.resolving.push(current);
            g.announce_current(Runner, source, false).unwrap();
            let mut cards = std::mem::take(&mut g.corp.hand);
            let offered = |g: &Game| {
                g.actions()
                    .iter()
                    .any(|a| matches!(a, Action::Rez { uid: id, .. } if *id == uid))
            };
            assert!(!offered(&g));
            g.keep_turn_pass().unwrap();
            g.corp.hand.push(cards.pop().unwrap());
            assert!(!g.kept_start());
            assert_eq!(offered(&g), print == "nico_campaign");
            g.keep_turn_pass().unwrap();
            for _ in 0..2 {
                g.corp.hand.push(cards.pop().unwrap());
                assert!(g.kept_start());
            }
            g.corp.hand.push(cards.pop().unwrap());
            assert!(!g.kept_start());
            assert_eq!(offered(&g), print != "offworld_office");
        }
    }

    #[test]
    fn newly_affordable_hidden_roots_share_the_stop_but_only_the_owner_can_rez() {
        for print in ["nico_campaign", "offworld_office"] {
            let mut g = opening();
            let uid = hidden(&mut g, print);
            g.corp.credits = 0;
            assert_eq!(g.actions(), [Action::Continue]);
            g.keep_turn_pass().unwrap();
            g.corp.credits = 3;
            assert!(!g.kept_start());
            assert_eq!(g.kept_turns(Corp), ["corp"]);
            assert_eq!(
                g.actions()
                    .iter()
                    .any(|a| matches!(a,Action::Rez {uid:id,..} if *id==uid)),
                print == "nico_campaign"
            );
        }
    }

    #[test]
    fn scoring_thresholds_renew_a_pass_without_disclosing_the_hidden_root() {
        let mut g = opening();
        let uid = hidden(&mut g, "regulatory_capture");
        g.piece_mut(uid).unwrap().advancement = 5;
        g.keep_turn_pass().unwrap();
        assert!(!g.actions().contains(&Action::Score(uid)));
        g.bad_pub += 1;
        assert!(!g.kept_start());
        assert!(g.actions().contains(&Action::Score(uid)));

        for print in ["blood_in_the_water", "nico_campaign"] {
            let mut g = opening();
            let uid = hidden(&mut g, print);
            g.piece_mut(uid).unwrap().advancement = 3;
            g.keep_turn_pass().unwrap();
            g.runner.hand.truncate(4);
            assert!(g.kept_start());
            g.runner.hand.truncate(3);
            assert!(!g.kept_start());
            assert_eq!(
                g.actions().contains(&Action::Score(uid)),
                print == "blood_in_the_water"
            );
        }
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
        g.corp.points += 2;
        hidden(&mut g, "nico_campaign");
        g.runner.credits = 2;
        assert!(g.kept_start());
        g.piece_mut(search).unwrap().power = 1;
        assert!(!g.kept_start());
        g.keep_turn_pass().unwrap();
        install(&mut g, "dzmz_optimizer");
        assert!(!g.kept_start());
        g.keep_turn_pass().unwrap();
        g.runner_state.this_turn.installed_program = Some(g.serial);
        assert!(!g.kept_start());
    }
}
