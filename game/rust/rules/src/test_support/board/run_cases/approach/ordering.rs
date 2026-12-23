//! Independent incomes commute. An advancement, draw, or conditional access
//! still belongs to a player when it can change the remaining resolutions.
use super::*;

fn payouts(g: &mut Game) {
    g.active = Corp;
    g.side = Corp;
    g.phase = Phase::Action;
    g.corp_start_triggers().unwrap();
    g.resolve_forced().unwrap();
}

fn site(g: &Game, uid: Uid) -> String {
    g.servers
        .iter()
        .find(|s| s.root.iter().any(|p| p.uid == uid))
        .unwrap()
        .id
        .clone()
}

fn discard(g: &mut Game, name: &str) -> Uid {
    let piece = g.create_copy(id(name).unwrap()).unwrap();
    let uid = piece.uid;
    g.corp.discard.insert(0, piece);
    uid
}

// smartOrder:7
#[test]
fn a_zero_advancement_income_can_resolve_before_or_after_its_grid() {
    for installed in ["ubiquitous_vig", "la_costa_grid"] {
        for advance in [true, false] {
            let mut g = smart();
            let first = rez(&mut g, installed, "new");
            let name = site(&g, first);
            let (vig, grid) = if installed == "ubiquitous_vig" {
                (first, rez(&mut g, "la_costa_grid", &name))
            } else {
                (rez(&mut g, "ubiquitous_vig", &name), first)
            };
            let pool = g.corp.credits;
            payouts(&mut g);
            let mut purposes = vec![];
            for source in [if advance { grid } else { vig }, vig] {
                let actions = g.actions();
                let rendered = board(&g, Corp);
                let purpose = rendered["actions"][0]["pickPurpose"]
                    .as_str()
                    .unwrap_or_else(|| panic!("{actions:?}"));
                purposes.push(purpose.to_string());
                g.apply(Action::Select(source)).unwrap();
            }
            assert_eq!(purposes, ["order", "advance"]);
            assert_eq!(piece(&g, vig).advancement, 1);
            assert_eq!(g.corp.credits, pool + i16::from(advance));
        }
    }
}

// smartOrder:58
#[test]
fn a_local_advancement_source_cannot_change_the_quote_on_a_different_server() {
    for name in [
        "hearts_and_minds",
        "cohort_guidance_program",
        "la_costa_grid",
    ] {
        let mut g = smart();
        let vig = rez(&mut g, "ubiquitous_vig", "new");
        g.piece_mut(vig).unwrap().advancement = 2;
        rez(&mut g, name, "new");
        rez(&mut g, "refuge_campaign", "new");
        rez(&mut g, "clearinghouse", "new");
        discard(&mut g, "hedge_fund");
        payouts(&mut g);
        let index = g
            .actions()
            .iter()
            .position(|a| a == &Action::Select(vig))
            .unwrap_or_else(|| panic!("{name} {:?}", g.actions()));
        let income = board(&g, Corp)["actions"][index]["triggerIncome"].as_i64();
        assert_eq!(income, (name == "la_costa_grid").then_some(2), "{name}");
    }
}

// smartOrder:74
#[test]
fn identical_reveals_or_draws_commute_but_not_draw_then_reveal() {
    for reveal in [false, true] {
        let mut g = smart();
        let name = if reveal {
            "public_health_portal"
        } else {
            "anthill_excavation_contract"
        };
        for _ in 0..2 {
            rez(&mut g, name, "new");
        }
        rez(&mut g, "refuge_campaign", "new");
        let pool = g.corp.credits;
        let hand = g.corp.hand.len();
        let top = g.corp.deck[0].uid;
        payouts(&mut g);
        assert!(g.trigger_order().is_empty(), "{name}");
        assert_eq!(g.corp.credits, pool + if reveal { 6 } else { 10 });
        assert_eq!(g.corp.hand.len(), hand + if reveal { 0 } else { 2 });
        assert_eq!(g.corp.deck[0].uid == top, reveal);
        assert_eq!(!g.revealed.is_empty(), reveal);
    }
    for other in [
        "public_health_portal",
        "empty deck",
        "final payment",
        "manual",
    ] {
        let mut g = smart();
        let anthill = rez(&mut g, "anthill_excavation_contract", "new");
        rez(
            &mut g,
            if other == "public_health_portal" {
                other
            } else {
                "refuge_campaign"
            },
            "new",
        );
        match other {
            "empty deck" => g.corp.deck.clear(),
            "final payment" => g.piece_mut(anthill).unwrap().credits = 4,
            "manual" => g.manual_windows[Corp as usize] = true,
            _ => {}
        }
        payouts(&mut g);
        assert_eq!(g.trigger_order().len(), 2, "{other}");
        assert_eq!(
            board(&g, Corp)["actions"][0]["pickPurpose"],
            "order",
            "{other}"
        );
    }
}

// smartOrder:101
#[test]
fn an_entirely_dormant_archives_group_skips_order_but_every_card_counts() {
    for ids in [vec!["mavirus", "esca"], vec!["mavirus"; 3]] {
        let mut g = smart();
        g.runner.credits = 0;
        for name in &ids {
            discard(&mut g, name);
        }
        g.begin_recording();
        approach(&mut g, "archives");
        walk(&mut g, Runner, |g, menu| {
            if run::combined_movement(g) {
                assert_eq!(
                    menu,
                    &[Action::Continue, Action::Encounter(Choice::JackOut)]
                );
            } else {
                assert_eq!(menu, &[Action::Continue]);
            }
            None
        });
        assert_eq!(
            g.activity()
                .events
                .iter()
                .filter(|e| matches!(e.fact, crate::Occurrence::Accessed { .. }))
                .count(),
            ids.len()
        );
    }
    for tag_first in [true, false] {
        let mut g = smart();
        g.runner.credits = 0;
        for _ in 0..5 {
            add(&mut g, "sure_gamble");
        }
        let first = discard(&mut g, "esca");
        let second = discard(&mut g, "increased_drop_rates");
        let grip = g.runner.hand.len();
        approach(&mut g, "archives");
        let mut ordered = false;
        walk(&mut g, Runner, |g, menu| {
            let pick = Action::Encounter(Choice::Archives(if tag_first { second } else { first }));
            if !ordered && menu.contains(&pick) {
                ordered = true;
                assert_eq!(board(g, Runner)["actions"][0]["pickPurpose"], "access");
                Some(pick)
            } else if g.window().is_none() {
                assert_eq!(g.accessed_card(), Some(second), "{menu:?}");
                Some(Action::Answer(true))
            } else {
                None
            }
        });
        assert!(ordered);
        assert_eq!(g.runner.tags, 1);
        assert_eq!(g.runner.hand.len(), grip - usize::from(tag_first));
    }
}
