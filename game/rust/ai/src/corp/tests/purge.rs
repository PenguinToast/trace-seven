//! Compare purging with taking a real action while that same registered
//! grip and stack can replace the lost cash or counters.
use super::office::*;
use trace7_rules::observation::PickPurpose;
use trace7_rules::{Uid, id};

fn table() -> Office {
    let mut t = Office::listed(&[("sure_gamble", 3), ("fermenter", 3), ("leech", 2)]);
    t.game.corp.credits = 10;
    t.game.runner.credits = 1;
    t
}
fn virus(t: &mut Office, name: &str, counters: i16) -> Uid {
    let uid = t.rig(name);
    t.game.piece_mut(uid).unwrap().virus = counters;
    uid
}

#[test]
fn deny_a_large_cash_out_unless_counter_growth_an_existing_score_or_runner_cash_outweigh_it() {
    let mut t = table();
    let cash = virus(&mut t, "fermenter", 0);
    assert_ne!(t.pick().kind, "purge");
    t.game.piece_mut(cash).unwrap().virus = 4;
    assert_eq!(t.pick().kind, "purge");
    t.game.runner.credits = 12;
    assert_ne!(t.pick().kind, "purge");
    t.game.runner.credits = 1;
    let target = t.put("offworld_office", "new");
    t.game.piece_mut(target).unwrap().advancement = 1;
    assert_eq!(t.pick().kind, "advance");
}

fn payday(n: i16) -> Office {
    let mut t = table();
    t.opponent.insert(id("marjanah").unwrap(), 1);
    t.live("maskirovka", "hq");
    t.rig("marjanah");
    virus(&mut t, "fermenter", n);
    t.add("offworld_office");
    t.game.runner.credits = 0;
    t
}
#[test]
fn a_smaller_payout_matters_only_if_it_opens_a_winning_steal() {
    let mut t = payday(2);
    assert_ne!(t.pick().kind, "purge");
    t.game.runner.points = t.game.goal - 2;
    assert_eq!(t.pick().kind, "purge");
    t.live("pharos", "hq");
    assert_ne!(t.pick().kind, "purge");
}
#[test]
fn a_permanent_answer_beats_the_purge_only_when_the_rez_is_funded() {
    let mut t = payday(1);
    t.game.runner.points = t.game.goal - 2;
    let ice = t.add("afshar");
    t.game.corp.credits = t.piece(ice).id.card().cost.unwrap();
    assert_eq!(t.pick().kind, "purge");
    t.game.corp.credits += 1;
    let guard = t.pick();
    assert_eq!(guard.card, t.handle(ice));
    assert_eq!(guard.server.as_deref(), Some("hq"));
}
#[test]
fn medium_changes_plans_when_a_purge_cannot_keep_the_scoring_room_closed() {
    let mut t = table();
    t.level = 1;
    t.opponent.clear();
    t.game.corp.credits = 20;
    t.live("palisade", "new");
    let breaker = virus(&mut t, "audrey_v2", 6);
    for _ in 0..4 {
        t.add("sure_gamble");
    }
    for _ in 0..3 {
        t.add("offworld_office");
    }
    let v = t.observe();
    let d = crate::decide(&v, &t.memory, t.context()).unwrap();
    assert_eq!(v.offers[d.index].kind, "purge");
    t.memory = d.memory;
    t.game.turn += 1;
    assert_ne!(t.pick().kind, "purge");
    t.game.piece_mut(breaker).unwrap().virus = 0;
    assert_eq!(t.pick().kind, "play");
}
#[test]
fn a_single_subroutine_stays_broken_after_growth_but_a_stripped_audrey_loses_it() {
    for name in ["botulus", "audrey_v2"] {
        let mut t = table();
        t.opponent.insert(id(name).unwrap(), 1);
        let wall = t.live("palisade", "hq");
        let breaker = virus(&mut t, name, 4);
        if name == "botulus" {
            t.game.piece_mut(breaker).unwrap().host = Some(wall);
        }
        t.add("sure_gamble");
        t.add("offworld_office");
        t.game.runner.points = t.game.goal - 2;
        assert_eq!(t.pick().kind == "purge", name == "audrey_v2", "{name}");
    }
}
#[test]
fn a_scored_sandbox_can_pay_for_an_empty_purge_once_per_turn() {
    let mut t = table();
    let score = t.copy("cyberdex_sandbox");
    t.game.corp.scored.push(score);
    t.game.corp.credits = 2;
    assert_eq!(t.act().kind, "purge");
    assert_eq!(t.game.corp.credits, 6);
    t.game.corp.clicks = 3;
    assert_ne!(t.pick().kind, "purge");
}

fn runner_window(t: &mut Office, phase: trace7_rules::Phase, paid: Option<(Uid, Uid)>) {
    use trace7_rules::{Action, Phase, Side::Runner};
    t.game.reopen_response(Runner).unwrap();
    t.game.active = Runner;
    t.game.side = Runner;
    t.game.phase = phase;
    let mut checked = paid.is_none();
    for _ in 0..24 {
        if let Some((grid, target)) = paid
            && !checked
            && t.game.corp.discard.iter().any(|p| p.uid == grid)
        {
            assert_eq!(t.piece(target).virus, 0);
            checked = true;
        }
        if t.game.phase == Phase::Action {
            assert!(checked, "paid purge must occur in the window");
            return;
        }
        if t.game.side == Runner {
            let legal = t.game.actions();
            let pass = legal
                .iter()
                .find(|a| **a == Action::Continue)
                .unwrap_or(&legal[0]);
            t.apply(pass.clone());
        } else {
            t.step();
        }
    }
    panic!("Unsettled Runner window {:?}", t.game.actions());
}

#[test]
fn paid_purge_precedes_a_cashout_or_the_matching_hosts_recurring_derez() {
    for (name, shared) in [
        ("fermenter", false),
        ("tranquilizer", false),
        ("tranquilizer", true),
    ] {
        let mut t = table();
        if shared {
            t.opponent.insert(id("hivemind").unwrap(), 1);
            virus(&mut t, "hivemind", 1);
        }
        t.opponent.insert(id(name).unwrap(), 2);
        let ice = t.live("pharos", "rd");
        let payout = name == "fermenter";
        let target = virus(&mut t, name, if payout { 3 } else { 2 - i16::from(shared) });
        if !payout {
            t.game.piece_mut(target).unwrap().host = Some(ice);
        }
        let grid = t.put("mavirus", "hq");
        runner_window(
            &mut t,
            if payout {
                trace7_rules::Phase::Response
            } else {
                trace7_rules::Phase::Start
            },
            Some((grid, target)),
        );
        assert!(t.game.corp.discard.iter().any(|p| p.uid == grid), "{name}");
        // In a full native start window the Runner's turn-start triggers
        // have already run. Tranquilizer just received its new counter.
        assert_eq!(t.piece(target).virus, if payout { 0 } else { 1 });
        assert_eq!(t.game.corp.credits, 7);
        assert!(t.piece(ice).rezzed);
    }
}

fn accessed_purge(t: &mut Office, accept: bool) {
    let mut answers = Vec::new();
    // The reference isolates an access rather than asking the Corp
    // to choose whether to rez the source at approach.
    super::secure::run_with(t, "rd", |t| {
        if t.game.actions().contains(&trace7_rules::Action::Continue) {
            t.apply(trace7_rules::Action::Continue);
            return;
        }
        let offer = t.step();
        if offer.answer == Some(true) {
            assert_eq!(
                offer.pick_purpose,
                Some(PickPurpose::Purge),
                "unexpected generic yes"
            );
        }
        if offer.pick_purpose == Some(PickPurpose::Purge) {
            answers.push(offer.answer);
        }
    });
    assert_eq!(answers, [Some(accept)]);
}

#[test]
fn hold_the_purge_until_it_has_a_target_even_after_rezzing_the_upgrade() {
    let mut t = table();
    t.game.corp.clicks = 1;
    let grid = t.add("cyberdex_virus_suite");
    let pick = t.pick();
    assert_eq!(pick.card, t.handle(grid));
    assert_eq!(pick.server.as_deref(), Some("rd"));
    let mut t = table();
    let placed = t.put("cyberdex_virus_suite", "rd");
    let leech = virus(&mut t, "leech", 0);
    let mut rezzed = false;
    let mut free = false;
    super::secure::run_with(&mut t, "rd", |t| {
        let can_rez = t
            .game
            .actions()
            .iter()
            .any(|a| matches!(a, trace7_rules::Action::Rez { uid, .. } if *uid == placed));
        let counters = t.piece(leech).virus;
        let action = t.step();
        if action.answer == Some(true) && counters == 1 {
            free = true;
        }
        if can_rez {
            assert_eq!(action.kind, "rez");
            rezzed = t.piece(placed).rezzed;
        }
        assert_ne!(action.kind, "ability");
    });
    // The successful run now creates a target for the free access
    // trigger. Keep the upgrade's paid ability for a future run.
    assert!(rezzed && free);
    assert_eq!(t.piece(leech).virus, 0);
}

#[test]
fn save_rez_money_for_hq_then_purge_for_free_on_access() {
    let mut t = table();
    let ice = t.put("pharos", "hq");
    t.add("offworld_office");
    let grid = t.put("mavirus", "rd");
    let cash = virus(&mut t, "fermenter", 3);
    let fee = t.piece(ice).id.card().cost.unwrap();
    t.game.corp.credits = fee;
    runner_window(&mut t, trace7_rules::Phase::Response, None);
    assert!(!t.piece(grid).rezzed);
    assert_eq!(t.piece(cash).virus, 3);
    t.game.runner.credits = 15;
    accessed_purge(&mut t, true);
    assert_eq!(t.piece(cash).virus, 0);
    assert_eq!(t.game.corp.credits, fee);
}

#[test]
fn decline_a_purge_that_would_trash_hq_and_select_the_most_valuable_stack_instead() {
    let mut t = table();
    t.opponent.insert(id("heliamphora").unwrap(), 1);
    let plant = t.rig("heliamphora");
    let cash = virus(&mut t, "fermenter", 3);
    // The reference starts on access. The native run earns its sixth
    // counter on central success before that same access.
    let leech = virus(&mut t, "leech", 5);
    let agenda = t.add("offworld_office");
    let clear = t.add("business_as_usual");
    t.top("mavirus");
    t.game.reopen_response(trace7_rules::Side::Runner).unwrap();
    accessed_purge(&mut t, false);
    assert_eq!(t.piece(cash).virus, 3);
    assert_eq!(t.piece(leech).virus, 6);
    t.game.active = trace7_rules::Side::Corp;
    t.game.side = trace7_rules::Side::Corp;
    t.game.corp.clicks = 3;
    assert_eq!(t.act().card, t.handle(clear));
    assert_eq!(t.piece(cash).virus, 0);
    assert_eq!(t.piece(leech).virus, 6);
    assert!(t.in_hq(agenda));
    assert!(t.game.rig.iter().any(|p| p.uid == plant));
}

mod prepare {
    use super::*;
    use crate::tests::pilot::{Pilot, registered, registration};
    use trace7_live::manual::ManualMatch;
    use trace7_rules::{
        Phase, Piece, Server,
        Side::{Corp, Runner},
    };

    fn remove(stack: &mut Vec<Piece>, name: &str) -> Piece {
        let slot = stack.iter().position(|p| p.id.name() == name).unwrap();
        stack.remove(slot)
    }

    fn last_click(ice: &str, match_point: bool) -> (Office, Uid, Uid) {
        let decks = ["adv-hb", "adv-shaper"].map(|key| {
            let mut deck = registration(key).clone();
            for hint in ["opening", "watch", "counter"] {
                deck.as_object_mut().unwrap().remove(hint);
            }
            deck
        });
        let dealt =
            ManualMatch::from_decks("last-click purge", &serde_json::to_vec(&decks).unwrap())
                .unwrap();
        let mut t = Office::new();
        t.game = dealt.trusted_game().clone();
        t.own = registered("adv-hb");
        t.opponent = registered("adv-shaper");
        let c = &mut t.game.corp;
        c.deck.append(&mut c.hand);
        let bass = remove(&mut c.deck, "bass_ch1r180g4");
        let agenda = remove(&mut c.deck, "project_ingatan");
        c.hand.push(remove(&mut c.deck, "seamless_launch"));
        let guard = remove(&mut c.deck, ice);
        c.deck.insert(0, guard);
        let (bass_uid, agenda_uid) = (bass.uid, agenda.uid);
        for p in [bass, agenda] {
            let mut site = Server::new(format!("remote{}", t.game.next_remote));
            site.root.push(p);
            t.game.next_remote += 1;
            t.game.servers.push(site);
        }
        let runner = &mut t.game.runner;
        let mut conduit = if runner.deck.iter().any(|p| p.id.name() == "conduit") {
            remove(&mut runner.deck, "conduit")
        } else {
            remove(&mut runner.hand, "conduit")
        };
        let uid = conduit.uid;
        conduit.faceup = true;
        conduit.virus = 5;
        runner.credits = 2;
        t.game.rig.push(conduit);
        t.game.runner.points = t.game.goal - 2;
        if match_point {
            t.game.corp.points = t.game.goal - 2;
        }
        // Keep both hands. Enter the first ordinary scoring window after
        // the mandatory draw with the two existing installations in place.
        t.game.active = Corp;
        t.game.side = Corp;
        t.game.turn = 1;
        t.game.serial = 1;
        t.game.phase = Phase::Response;
        t.game.combine().unwrap();
        t.game.corp.clicks = 3;
        t.game.draw(Corp, 1).unwrap();
        let mut partner = Pilot::rig(Runner);
        partner.own = registered("adv-shaper");
        partner.opponent = registered("adv-hb");
        let mut actions = vec![];
        for _ in 0..32 {
            if t.game.winner.is_some() || t.game.active != Corp {
                break;
            }
            if t.game.phase == Phase::Response && t.game.can_combine() {
                t.game.combine().unwrap();
            }
            let a = if t.game.side == Corp {
                t.step()
            } else {
                std::mem::swap(&mut t.game, &mut partner.game);
                let play = partner.step();
                std::mem::swap(&mut t.game, &mut partner.game);
                play
            };
            actions.push((a.kind, a.id.map(|p| p.name()), a.mode));
        }
        assert!(t.scored(agenda_uid), "{actions:?}");
        (t, bass_uid, uid)
    }

    #[test]
    fn a_distinct_fourth_click_and_a_trashed_accelerator_stop_lethal_extra_accesses() {
        let (t, bass, conduit) = last_click("bumi_1_0", false);
        assert_eq!(t.game.active, Runner);
        assert_eq!(t.game.corp.credits, 0);
        assert!(t.game.corp.discard.iter().any(|p| p.uid == bass));
        assert_eq!(t.piece(conduit).virus, 0);
    }

    #[test]
    fn keep_the_accelerator_when_a_funded_stop_or_winning_score_already_protects_rd() {
        let (t, bass, _) = last_click("palisade", false);
        assert!(!t.piece(bass).rezzed);
        assert!(
            t.game
                .servers
                .iter()
                .flat_map(|s| &s.root)
                .any(|p| p.uid == bass)
        );
        assert!(
            t.game
                .server("rd")
                .unwrap()
                .ice
                .iter()
                .any(|p| p.id.name() == "palisade")
        );
        assert_eq!(last_click("bumi_1_0", true).0.game.winner, Some(Corp));
    }
}

#[test]
fn the_last_rez_window_can_turn_a_free_purge_into_lethal_access_damage() {
    use trace7_rules::{
        Action, Phase,
        Side::{Corp, Runner},
    };
    for (cards, bank, should_rez) in [(0, 3, true), (1, 3, false), (1, 8, true)] {
        let mut t = table();
        let grid = t.put("mavirus", "new");
        let site = t.site(grid);
        t.put("offworld_office", &site);
        t.game.corp.credits = bank;
        t.game.runner.hand.clear();
        for _ in 0..cards {
            t.game.draw(Runner, 1).unwrap();
        }
        assert_eq!(t.game.runner.hand.len(), cards);
        t.game.side = Runner;
        t.game.active = Runner;
        t.game.phase = Phase::Action;
        t.apply(Action::Run(site));
        for _ in 0..24 {
            if t.game.side == Corp {
                let v = t.game.observe(Corp, &t.game.actions()).unwrap();
                if v.run.as_ref().is_some_and(|r| r.phase == "approach-server") {
                    let answer = t.step();
                    assert_eq!(
                        answer.kind == "rez",
                        should_rez,
                        "{cards} card(s), {bank} credits, {:?}",
                        answer.kind
                    );
                    if should_rez {
                        assert_eq!(answer.card, t.handle(grid));
                    }
                    assert_eq!(t.piece(grid).rezzed, should_rez);
                    break;
                }
                assert_ne!(t.step().kind, "rez");
            } else {
                t.apply(Action::Continue);
            }
        }
        assert_eq!(t.piece(grid).rezzed, should_rez);
    }
}

#[test]
fn purge_forecasts_the_whole_rig_before_valuing_hq() {
    for (local, shared) in [(6, 0), (3, 3), (1, 5), (0, 6)] {
        let mut t = Office::listed(&[("aumakua", 1), ("hivemind", 1)]);
        t.live("lotus_field", "hq");
        t.add("offworld_office");
        t.game.runner.points = t.game.goal - 2;
        t.game.runner.credits = 10;
        let breaker = virus(&mut t, "aumakua", local);
        virus(&mut t, "hivemind", shared);
        let v = t.observe();
        let x = crate::Seat::new(&v, &t.memory, t.context());
        let strength = |clicks| {
            x.after_purge(x.server("hq"), clicks, |seat| {
                seat.rig()
                    .find(|p| p.id == id("aumakua").ok())
                    .unwrap()
                    .strength
            })
        };
        assert_eq!(trace7_rules::run::strength(&t.game, breaker), Some(6));
        assert_eq!(strength(0), Some(0));
        assert_eq!(strength(3), Some(3));
        assert_eq!(t.pick().kind, "purge");
        t.choose(|a| a.kind == "purge");
        assert_eq!(trace7_rules::run::strength(&t.game, breaker), Some(0));
    }
}

#[test]
fn a_protected_donor_keeps_one_physical_counter_for_two_programs() {
    let mut t = Office::listed(&[
        ("aumakua", 1),
        ("conduit", 1),
        ("hivemind", 1),
        ("progenitor", 1),
        ("leprechaun", 1),
    ]);
    let outer = t.rig("leprechaun");
    let host = t.rig("progenitor");
    t.game.piece_mut(host).unwrap().host = Some(outer);
    let donor = virus(&mut t, "hivemind", 3);
    t.game.piece_mut(donor).unwrap().host = Some(host);
    let breaker = virus(&mut t, "aumakua", 2);
    let access = virus(&mut t, "conduit", 1);
    let v = t.observe();
    let x = crate::Seat::new(&v, &t.memory, t.context());
    let top = x.rig().find(|p| p.id == id("leprechaun").ok()).unwrap();
    x.with_rig(x.balances(), &[top.uid.as_str()], None, |seat| {
        assert!(!seat.installed("hivemind"));
        let tool = seat.rig().find(|p| p.id == id("aumakua").ok()).unwrap();
        assert_eq!(seat.counted_viruses(tool, false), 2);
        assert_eq!(tool.strength, Some(2));
    });
    x.after_purge(x.server("rd"), 0, |seat| {
        let card = |name| seat.rig().find(|p| p.id == id(name).ok()).unwrap();
        assert_eq!(card("hivemind").counters.virus, 1);
        assert_eq!(card("aumakua").counters.virus, 0);
        assert_eq!(card("aumakua").strength, Some(1));
        assert_eq!(seat.counted_viruses(card("conduit"), false), 1);
    });
    t.choose(|a| a.kind == "purge");
    assert_eq!(t.piece(donor).virus, 1);
    assert_eq!(trace7_rules::run::strength(&t.game, breaker), Some(1));
    assert_eq!(t.game.viruses(t.piece(access)), 1);
}

#[test]
fn a_purge_only_defends_hq_if_the_breaker_cannot_regrow_before_the_run() {
    let mut t = Office::listed(&[("aumakua", 1)]);
    t.live("lotus_field", "hq");
    t.add("offworld_office");
    t.game.runner.points = t.game.goal - 2;
    t.game.runner.credits = 10;
    virus(&mut t, "aumakua", 6);
    let mut v = t.observe();
    for (strength, protected) in [(4, true), (3, false)] {
        v.servers.iter_mut().find(|s| s.id == "hq").unwrap().ice[0].strength = Some(strength);
        let x = crate::Seat::new(&v, &t.memory, t.context());
        assert_eq!(x.purge() > 0, protected);
    }
}

#[test]
fn a_purge_leaves_the_runners_disposable_breaks_available() {
    for counters in [0, 1] {
        let mut t = Office::listed(&[
            ("endless_hunger", 1),
            ("data_folding", 1),
            ("leech", 1),
            ("sure_gamble", 8),
        ]);
        t.live("kakugo", "hq");
        t.add("offworld_office");
        t.rig("endless_hunger");
        let sacrifice = t.rig("data_folding");
        t.game.piece_mut(sacrifice).unwrap().faceup = false;
        if counters > 0 {
            virus(&mut t, "leech", counters);
        }
        for _ in 0..3 {
            t.add("sure_gamble");
        }
        t.game.runner.points = t.game.goal - 2;
        t.game.runner.credits = 9;
        t.game.corp.credits = 7;
        assert_ne!(t.pick().kind, "purge");
    }
}

#[test]
fn close_rd_with_ice_that_stops_the_breach_or_outpaces_regrowth() {
    let setup = |fracter: bool| {
        let mut t = Office::listed(&[
            ("conduit", 1),
            ("sure_gamble", 8),
            ("rising_tide", u16::from(fracter)),
        ]);
        let ice = t.add("ablative_barrier");
        t.own = pool(&[
            ("offworld_office", 2),
            ("hedge_fund", 8),
            ("ablative_barrier", 1),
        ]);
        t.top("offworld_office");
        t.top("offworld_office");
        t.game.turn = 7;
        t.game.runner.points = t.game.goal - 4;
        t.game.runner.credits = 0;
        t.game.corp.credits = t.piece(ice).id.card().cost.unwrap();
        virus(&mut t, "conduit", 4);
        if fracter {
            t.rig("rising_tide");
        }
        (t, ice)
    };
    // A permanent stop needs no follow-up purge.
    let (mut t, ice) = setup(false);
    t.act();
    assert_eq!(t.site(ice), "rd");
    t.game.corp.clicks = 3;
    assert_ne!(t.pick().kind, "purge");

    // Recharging four counters on open R&D is free. With one credit
    // per visit and no money, the Runner can only add two per turn.
    let (mut t, ice) = setup(true);
    let price = t.game.corp.credits;
    t.game.corp.credits = price - 1;
    assert_eq!(t.pick().kind, "purge");
    t.game.corp.credits = price;
    let chosen = t.pick();
    assert_eq!(chosen.card, t.handle(ice));
    assert_eq!(chosen.server.as_deref(), Some("rd"));

    // Drafter's subroutines have value, but the Runner can let them
    // resolve and still reach R&D without paying to break them.
    let (mut other, held) = setup(true);
    other.game.piece_mut(held).unwrap().id = id("drafter").unwrap();
    other.own.remove(&id("ablative_barrier").unwrap());
    other.own.insert(id("drafter").unwrap(), 1);
    other.game.corp.credits = 7;
    assert_eq!(other.pick().kind, "purge");

    // Prefer the reset if a single theft can win, or the Runner
    // can already afford all four visits through the same ice.
    t.game.runner.points += 2;
    assert_eq!(t.pick().kind, "purge");
    t.game.runner.points -= 2;
    t.game.runner.credits = 4;
    assert_eq!(t.pick().kind, "purge");
}

#[test]
fn a_host_preserves_part_of_a_programs_payout_through_a_purge() {
    let mut t = table();
    let tool = virus(&mut t, "fermenter", 3);
    assert_eq!(t.pick().kind, "purge");
    let host = t.rig("progenitor");
    t.opponent.insert(id("progenitor").unwrap(), 1);
    t.game.piece_mut(tool).unwrap().host = Some(host);
    // One protected counter drops the denied payout from six to four.
    assert_ne!(t.pick().kind, "purge");
    t.game.piece_mut(tool).unwrap().virus += 1;
    assert_eq!(t.act().kind, "purge");
    assert_eq!(t.piece(tool).virus, 1);
}

#[test]
fn the_first_affordable_rez_can_narrow_a_conduit_breach_even_through_a_decoder() {
    let mut t = Office::listed(&[
        ("conduit", 1),
        ("unity", 1),
        ("carmen", 1),
        ("sure_gamble", 8),
    ]);
    t.own = pool(&[
        ("flyswatter", 1),
        ("karuna", 1),
        ("regolith_mining_license", 1),
        ("hedge_fund", 8),
        ("sericulture_expansion", 2),
    ]);
    t.top("sericulture_expansion");
    t.top("sericulture_expansion");
    t.live("karuna", "rd");
    let ice = t.add("flyswatter");
    t.add("regolith_mining_license");
    t.game.turn = 12;
    t.game.runner.points = t.game.goal - 1;
    t.game.runner.credits = 6;
    t.game.corp.credits = 6;
    t.rig("unity");
    t.rig("carmen");
    virus(&mut t, "conduit", 3);
    t.act();
    assert_eq!(t.site(ice), "rd");

    let exposure = |t: &Office, bank| {
        let v = t.observe();
        let x = crate::Seat::new(&v, &t.memory, t.context());
        let site = x.server("rd");
        let guard = x.guard(site, bank);
        assert!(!guard.stop);
        x.funded_central_win(site, guard, bank, None, None).unwrap()
    };
    let funded = exposure(&t, 2);
    assert!(funded > 0.);
    assert!(exposure(&t, 1) > funded);
    t.game.piece_mut(ice).unwrap().faceup = true;
    t.game.piece_mut(ice).unwrap().rezzed = true;
    assert!(exposure(&t, 2) > funded);
}
