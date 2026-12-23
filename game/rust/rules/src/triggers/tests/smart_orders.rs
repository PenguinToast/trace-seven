//! The same simultaneous instructions must be available before automation,
//! including after a reconnect. Only independent payouts can skip the picker.
use crate::{
    Action, Effect, Game, Phase, Server,
    Side::{Corp, Runner},
    Uid, id,
    run::{Choice, Window},
    runner,
    test_support::{install, restore, table},
};

fn resume_smart(g: &mut Game, sources: &[Uid]) {
    let manual = g.resolve_forced().unwrap();
    assert_eq!(manual.len(), sources.len(), "{manual:?}");
    for uid in sources {
        assert!(
            manual.iter().any(|a| g
                .order_binding(a)
                .is_some_and(|(_, source, _)| source == *uid)),
            "{uid:?} missing from {manual:?}"
        );
    }
    *g = restore(g);
    g.manual_windows[g.side as usize] = false;
    assert_eq!(g.legal_actions(), manual);
    g.resolve_forced().unwrap();
}

fn remote(g: &mut Game, print: &str) -> Uid {
    let uid = install(g, print);
    let mut site = Server::new(format!("remote{}", g.servers.len()));
    site.root.push(g.take(uid).unwrap());
    g.servers.push(site);
    uid
}

#[test]
fn an_unfunded_filter_allows_the_only_ready_payout_without_looking_at_rd() {
    for (print, income) in [("bladderwort", 1), ("nico_campaign", 3)] {
        for power in [0, 1, 2] {
            let mut g = table();
            g.corp.identity.id = id("au_co_the_gold_standard_in_clones").unwrap();
            g.corp.identity.power = power;
            let who = g.corp.identity.uid;
            let asset = remote(&mut g, print);
            if print == "nico_campaign" {
                g.piece_mut(asset).unwrap().credits = 9;
            }
            let (credits, hand) = (g.corp.credits, g.corp.hand.len());
            super::start(&mut g, Corp);
            resume_smart(&mut g, &[who, asset]);
            if power == 2 {
                assert_eq!((g.corp.credits, g.corp.hand.len()), (credits, hand));
                assert!(g.actions().contains(&Action::Select(who)));
                g.apply(Action::Select(asset)).unwrap();
                g.apply(Action::Answer(false)).unwrap();
            }
            assert_eq!(g.phase, Phase::Response);
            g.apply(Action::Continue).unwrap();
            g.apply(Action::Continue).unwrap();
            assert_eq!(g.phase, Phase::Action);
            assert_eq!(
                (g.corp.credits, g.corp.hand.len()),
                (credits + income, hand + 1)
            );
            assert_eq!(g.corp.identity.power, power);
            assert!(g.looks.iter().all(Vec::is_empty));
        }
    }
}

#[test]
fn an_earlier_damage_trigger_can_fund_the_filter_before_the_mandatory_draw() {
    let mut g = table();
    g.corp.identity.id = id("au_co_the_gold_standard_in_clones").unwrap();
    g.corp.identity.power = 1;
    let who = g.corp.identity.uid;
    let damage = remote(&mut g, "bladderwort");
    g.corp.credits = 3;
    let (hand, grip) = (g.corp.hand.len(), g.runner.hand.len());
    super::start(&mut g, Corp);
    resume_smart(&mut g, &[who, damage]);
    assert_eq!(g.runner.hand.len(), grip - 1);
    assert_eq!(g.corp.identity.power, 2);
    assert_eq!(g.corp.hand.len(), hand);
    assert!(g.looks.iter().all(Vec::is_empty));
    assert!(g.actions().contains(&Action::Answer(true)));
    g.apply(Action::Answer(false)).unwrap();
    assert_eq!(g.corp.identity.power, 2);
    assert_eq!(g.corp.hand.len(), hand + 1);
}

#[test]
fn fixed_rez_loads_and_the_prototype_counter_resolve_together() {
    for (print, stored) in [
        ("nico_campaign", 9),
        ("adonis_campaign", 12),
        ("eve_campaign", 16),
        ("launch_campaign", 6),
        ("marilyn_campaign", 8),
        ("otto_campaign", 6),
        ("anthill_excavation_contract", 8),
        ("regolith_mining_license", 15),
        ("private_contracts", 14),
    ] {
        let mut g = table();
        let watcher = remote(&mut g, "working_prototype");
        let asset = remote(&mut g, print);
        g.piece_mut(asset).unwrap().rezzed = false;
        let cost = g.piece(asset).unwrap().id.card().cost.unwrap();
        let bank = g.corp.credits;
        g.rez(asset, cost).unwrap();
        resume_smart(&mut g, &[asset, watcher]);
        assert_eq!(g.corp.credits, bank - cost);
        assert_eq!(g.piece(asset).unwrap().credits, stored, "{print}");
        assert_eq!(g.piece(watcher).unwrap().power, 1);
        assert!(g.trigger_order().is_empty());
    }
}

#[test]
fn a_foreign_rez_and_its_observer_pay_once_each() {
    let mut g = table();
    let exchange = remote(&mut g, "indian_union_stock_exchange");
    let asset = remote(&mut g, "advanced_assembly_lines");
    g.piece_mut(asset).unwrap().rezzed = false;
    let cost = g.piece(asset).unwrap().id.card().cost.unwrap();
    let bank = g.corp.credits;
    g.rez(asset, cost).unwrap();
    resume_smart(&mut g, &[asset, exchange]);
    assert_eq!(g.corp.credits, bank - cost + 4);
}

#[test]
fn two_first_run_payouts_return_priority_to_the_runner() {
    let mut g = table();
    let copies = [(); 2].map(|_| remote(&mut g, "tiered_subscription"));
    let bank = g.corp.credits;
    g.apply(Action::Run("rd".into())).unwrap();
    resume_smart(&mut g, &copies);
    assert_eq!(g.corp.credits, bank + 2);
    assert_eq!(g.side, Runner);
    assert_eq!(g.run.as_ref().unwrap().phase, Window::Initiation);
}

#[test]
fn automatic_start_income_keeps_the_investment_question() {
    let mut g = table();
    let exchange = remote(&mut g, "nasx");
    let income = remote(&mut g, "server_diagnostics");
    let before = g.corp.credits;
    super::start(&mut g, Corp);
    resume_smart(&mut g, &[exchange, income]);
    assert_eq!(g.prompt.unwrap().source, exchange);
    assert!(g.trigger_order().is_empty());
    assert_eq!(g.corp.credits, before + 3);
    assert_eq!(g.piece(exchange).unwrap().power, 0);
}

fn reach(g: &mut Game, server: &str, window: Window) {
    g.apply(Action::Run(server.into())).unwrap();
    for _ in 0..16 {
        if g.run.as_ref().is_some_and(|run| run.phase == window) {
            return;
        }
        g.apply(Action::Continue).unwrap();
    }
    panic!("Did not reach {window:?}");
}

#[test]
fn virus_programs_grow_only_on_the_matching_central() {
    for server in ["rd", "hq"] {
        let mut g = table();
        let medium = install(&mut g, "medium");
        let deep = install(&mut g, "deep_thought");
        let nerve = install(&mut g, "nerve_agent");
        let any = install(&mut g, "hemorrhage");
        reach(&mut g, server, Window::Success);
        if server == "rd" {
            resume_smart(&mut g, &[medium, deep, any]);
        } else {
            resume_smart(&mut g, &[nerve, any]);
        }
        assert_eq!(g.piece(medium).unwrap().virus, i16::from(server == "rd"));
        assert_eq!(g.piece(deep).unwrap().virus, i16::from(server == "rd"));
        assert_eq!(g.piece(nerve).unwrap().virus, i16::from(server == "hq"));
        assert_eq!(g.piece(any).unwrap().virus, 1);
    }
}

#[test]
fn first_run_event_refunds_a_click_and_pays_the_identity() {
    let mut g = table();
    g.runner.identity.id = id("ken_express_tenma_disappeared_clone").unwrap();
    let ken = g.runner.identity.uid;
    let swift = install(&mut g, "swift");
    let credits = g.runner.credits;
    let uid = g.runner.hand[0].uid;
    g.runner.hand[0].id = id("jailbreak").unwrap();
    g.apply(Action::Play { uid, cost: 0 }).unwrap();
    resume_smart(&mut g, &[ken, swift]);
    assert_eq!((g.runner.credits, g.runner.clicks), (credits + 1, 4));
    assert!(
        g.actions()
            .contains(&Action::Runner(runner::Choice::Run("hq".into())))
    );
}

#[test]
fn first_rez_pays_the_first_ice_and_matching_host_bonuses_once() {
    let mut g = table();
    g.runner.identity.id = id("los_data_hijacker").unwrap();
    let los = g.runner.identity.uid;
    let employee = install(&mut g, "compromised_employee");
    let ice = install(&mut g, "ice_wall");
    g.piece_mut(ice).unwrap().rezzed = false;
    let saci = install(&mut g, "saci");
    g.piece_mut(saci).unwrap().host = Some(ice);
    let credits = g.runner.credits;
    g.rez(ice, 1).unwrap();
    resume_smart(&mut g, &[los, employee, saci]);
    assert_eq!(g.runner.credits, credits + 6);
    g.derez(ice).unwrap();
    g.resolve_forced().unwrap();
    assert_eq!(g.runner.credits, credits + 9);
    g.rez(ice, 1).unwrap();
    g.resolve_forced().unwrap();
    assert_eq!(g.runner.credits, credits + 13);
}

#[test]
fn self_trash_draw_and_income_wait_for_a_draw_observer() {
    for observed in [false, true] {
        let mut g = table();
        g.runner.identity.id = id("armand_geist_walker_tech_lord").unwrap();
        let geist = g.runner.identity.uid;
        let trader = install(&mut g, "tech_trader");
        let uid = install(&mut g, "all_nighter");
        if observed {
            install(&mut g, "the_class_act");
        }
        let (credits, grip) = (g.runner.credits, g.runner.hand.len());
        g.apply(Action::Ability { uid, index: 0 }).unwrap();
        resume_smart(&mut g, &[geist, trader]);
        if observed {
            assert_eq!((g.runner.credits, g.runner.hand.len()), (credits, grip));
            g.apply(Action::Runner(runner::Choice::Order(trader)))
                .unwrap();
            assert_eq!(g.prompt.unwrap().effect, Effect::BottomBeforeDraw(1));
            g.apply(Action::Select(g.runner.deck[0].uid)).unwrap();
        }
        assert_eq!(
            (g.runner.credits, g.runner.hand.len()),
            (credits + 1, grip + 1)
        );
        assert_eq!(g.runner.clicks, 5);
    }
}

#[test]
fn a_host_modifier_activates_at_its_chosen_point_in_the_install_window() {
    let mut g = table();
    let ice = install(&mut g, "ice_wall");
    let other = install(&mut g, "enigma");
    let draw = install(&mut g, "lilypad");
    let program = g.runner.hand[0].uid;
    g.runner.hand[0].id = id("hush").unwrap();
    let action = g
        .actions()
        .into_iter()
        .find(|a| matches!(a, Action::Install { uid, .. } if *uid == program))
        .unwrap();
    g.apply(action).unwrap();
    g.apply(Action::Runner(runner::Choice::Host(ice))).unwrap();
    resume_smart(&mut g, &[program, draw]);
    assert!(!g.silenced_by_host(ice));

    for first in [draw, program] {
        let mut branch = restore(&g);
        branch
            .apply(Action::Runner(runner::Choice::Order(first)))
            .unwrap();
        assert_eq!(branch.prompt.unwrap().effect, Effect::OptionalDraw(1));
        assert_eq!(branch.silenced_by_host(ice), first == program);
        let mut resumed = restore(&branch);
        assert_eq!(resumed.silenced_by_host(ice), first == program);
        resumed.apply(Action::Answer(false)).unwrap();
        assert_eq!(resumed.host_suppressor(ice).unwrap().uid, program);
        resumed.rehost_on_ice(program, other).unwrap();
        assert!(!resumed.silenced_by_host(ice));
        assert_eq!(resumed.host_suppressor(other).unwrap().uid, program);
    }
}

#[test]
fn access_trash_preserves_the_order_choice_before_a_filtered_draw() {
    for observed in [false, true] {
        let mut g = table();
        g.runner.identity.id = id("rene_loup_arcemont_party_animal").unwrap();
        let rene = g.runner.identity.uid;
        let audrey = install(&mut g, "audrey_v2");
        if observed {
            install(&mut g, "the_class_act");
        }
        let target = id("regolith_mining_license").unwrap();
        for card in &mut g.corp.hand {
            card.id = target;
        }
        reach(&mut g, "hq", Window::Access);
        let price = target.card().trash.unwrap();
        let (paid, grip) = (g.runner.credits - price, g.runner.hand.len());
        g.apply(Action::Encounter(Choice::Trash(price))).unwrap();
        resume_smart(&mut g, &[rene, audrey]);
        if observed {
            assert_eq!(g.piece(audrey).unwrap().virus, 0);
            assert_eq!(g.runner.credits, paid);
            g.apply(Action::Runner(runner::Choice::Order(audrey)))
                .unwrap();
            assert_eq!(g.prompt.unwrap().effect, Effect::BottomBeforeDraw(1));
            g.apply(Action::Select(g.runner.deck[0].uid)).unwrap();
        }
        assert_eq!(g.piece(audrey).unwrap().virus, 1);
        assert_eq!(
            (g.runner.credits, g.runner.hand.len()),
            (paid + 1, grip + 1)
        );
    }
}

#[test]
fn success_pays_only_the_stowaway_protecting_the_attacked_server() {
    let mut g = table();
    install(&mut g, "akamatsu_mem_chip");
    let ice = install(&mut g, "ice_wall");
    g.piece_mut(ice).unwrap().rezzed = false;
    let other = install(&mut g, "enigma");
    let piece = g.take(other).unwrap();
    g.server_mut("rd").unwrap().ice.push(piece);
    let [local, _remote] = [ice, other].map(|host| {
        let uid = install(&mut g, "stowaway");
        g.piece_mut(uid).unwrap().host = Some(host);
        uid
    });
    let power = install(&mut g, "davinci");
    let virus = install(&mut g, "hemorrhage");
    let hq = install(&mut g, "pheromones");
    let credits = g.runner.credits;
    reach(&mut g, "hq", Window::Success);
    resume_smart(&mut g, &[local, power, virus, hq]);
    assert_eq!(g.piece(power).unwrap().power, 1);
    assert_eq!(g.piece(virus).unwrap().virus, 1);
    assert_eq!(g.piece(hq).unwrap().virus, 1);
    assert_eq!(g.runner.credits, credits + 2);
}

#[test]
fn income_eligibility_is_fixed_before_the_first_payout_crosses_six() {
    for (credits, ahead, gain) in [(5, true, 3), (6, true, 2), (5, false, 1), (6, false, 0)] {
        let mut g = table();
        g.runner.identity.id = id("iain_stirling_retired_spook").unwrap();
        let iain = g.runner.identity.uid;
        let dadiana = install(&mut g, "dadiana_chacon");
        g.corp.points = i16::from(ahead);
        g.runner.credits = credits;
        super::start(&mut g, Runner);
        if gain == 3 {
            resume_smart(&mut g, &[iain, dadiana]);
        }
        assert_eq!(g.runner.credits, credits + gain);
    }
}
