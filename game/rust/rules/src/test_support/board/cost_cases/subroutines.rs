//! tests/matches/iceSubroutines.test.ts
use super::*;

#[test]
fn single_stops_end_the_run_before_the_inner_data_mine() {
    for print in [
        "asteroid_belt",
        "bailiff",
        "bastion",
        "changeling",
        "descent",
        "fire_wall",
        "flyswatter",
        "galahad",
        "guard",
        "hafrun",
        "himitsu_bako",
        "iq",
        "kakugo",
        "klevetnik",
        "lotus_field",
        "magnet",
        "meru_mati",
        "mother_goddess",
        "next_bronze",
        "palisade",
        "paper_wall",
        "ping",
        "quandary",
        "quicksand",
        "rainbow",
        "sandstone",
        "seidr_adaptive_barrier",
        "self_adapting_code_wall",
        "tatu_bola",
        "thimblerig",
        "tmi",
        "vanilla",
        "wall_of_static",
        "wraparound",
    ] {
        let mut b = attack(json!(print), json!({"inner":["data_mine"]}));
        resolve(&mut b);
        assert!(b.game.run.is_none(), "{print}");
        assert_eq!(b.game.runner.hand.len(), 5, "{print}");
        assert_eq!(hq(&b).len(), 2, "{print}");
        if matches!(print, "sandstone" | "quicksand") {
            assert_eq!(
                strength(&b, 1),
                id(print).unwrap().card().strength.unwrap()
                    + if print == "sandstone" { -1 } else { 1 }
            );
        }
    }
}

#[test]
fn each_stopping_row_works_alone_and_other_rows_keep_their_order() {
    for (print, start, n) in [
        ("battlement", 0, 2),
        ("bran_1_0", 1, 2),
        ("bulwark", 1, 2),
        ("curtain_wall", 0, 3),
        ("eli_2_0", 1, 2),
        ("hadrians_wall", 0, 2),
        ("heimdall_1_0", 1, 2),
        ("heimdall_2_0", 1, 2),
        ("kessleroid", 0, 2),
        ("little_engine", 0, 2),
        ("logjam", 0, 3),
        ("n_pot", 0, 3),
        ("najja_1_0", 0, 2),
        ("oduduwa", 0, 2),
        ("pachinko", 0, 2),
        ("pharos", 1, 2),
        ("reverb", 0, 2),
        ("spiderweb", 0, 3),
        ("tocsin", 1, 2),
    ] {
        for leave in 0..=n {
            let mut b = attack(
                json!({"id":print,"hosted":[{"id":"botulus","counters":{"virus":n}}]}),
                json!({"runner":{"tags":1},"corp":{"scored":["project_atlas","project_atlas"]}}),
            );
            for row in 0..n {
                if row != leave {
                    break_row(&mut b, "botulus", start + row);
                }
            }
            if print == "bran_1_0" {
                choose(&mut b, "decline");
            }
            resolve(&mut b);
            assert_eq!(b.game.run.is_some(), leave == n, "{print} leave={leave}");
            match print {
                "little_engine" => {
                    assert_eq!(b.game.runner.credits, if leave == n { 21 } else { 16 })
                }
                "bulwark" => assert_eq!(b.game.corp.credits, if leave < n { 20 } else { 18 }),
                "logjam" => assert_eq!(b.game.corp.credits, if leave == 0 { 18 } else { 16 }),
                "heimdall_2_0" => assert_eq!(b.game.runner.core, 1 + u8::from(leave == 0)),
                _ => {}
            }
        }
    }
}

#[derive(Default)]
struct Outcome {
    end: bool,
    corp: i16,
    credits: i16,
    tags: u16,
    core: u8,
    hand: isize,
    click: i8,
    stack: isize,
}

#[test]
fn unbroken_effects_change_both_economies_hand_stack_clicks_and_damage_in_order() {
    // Omitted fields assert a zero delta from the common deal.
    macro_rules! outcomes {
        ($($name:literal => { $($field:ident: $value:expr),+ }),+ $(,)?) => {
            [$(($name, Outcome { $($field: $value,)+ ..Outcome::default() })),+]
        }
    }
    let outcomes = outcomes! {
        "afshar" => { credits: -2, end: true },
        "aimor" => { stack: -3 },
        "anemone" => { hand: -1 },
        "bathynomus" => { hand: -3 },
        "border_control" => { end: true, corp: 1 },
        "capacitor" => { corp: 1, end: true },
        "chiyashi" => { hand: -4, end: true },
        "chrysalis" => { hand: -2 },
        "congratulations" => { credits: 1, corp: 3 },
        "cortex_lock" => { hand: -3 },
        "data_mine" => { hand: -1 },
        "datapike" => { credits: -2, end: true },
        "diviner" => { hand: -1, end: true },
        "dna_tracker" => { hand: -3, credits: -6 },
        "doomscroll" => { tags: 1, hand: -3 },
        "enigma" => { click: -1, end: true },
        "envelope" => { hand: -1, end: true },
        "f2p" => { hand: 1, tags: 1 },
        "fenris" => { core: 1, hand: -1, end: true },
        "hakarl_1_0" => { core: 1, hand: -1, end: true },
        "hourglass" => { click: -3 },
        "hydra" => { end: true, hand: -3, corp: 5 },
        "ivik" => { hand: -2, end: true },
        "janus_1_0" => { core: 4, hand: -4 },
        "m_i_c" => { click: -2, end: true },
        "maskirovka" => { corp: 2, end: true },
        "merlin" => { hand: -2 },
        "neural_katana" => { hand: -3 },
        "nightdancer" => { click: -2 },
        "phoneutria" => { hand: -2, tags: 1 },
        "rime" => { credits: -1 },
        "sandman" => { hand: 2 },
        "special_offer" => { corp: 5 },
        "starlit_knight" => { tags: 2, end: true },
        "tollbooth" => { credits: -3, end: true },
        "tree_line" => { corp: 1, end: true },
        "universal_connectivity_fee" => { credits: -16 },
        "valentao" => { credits: -2, corp: 2, end: true },
        "vertigo" => { click: -1 },
        "vicsek" => { hand: -1, tags: 2 },
        "virtual_service_agent" => { tags: 1, credits: -1 },
        "wall_of_thorns" => { hand: -2, end: true },
        "brainstorm" => { core: 6, hand: -6 },
        "komainu" => { hand: -6 },
    };
    for (print, e) in outcomes {
        let mut b = attack(
            json!(print),
            json!({
                "corp":{"scored":["project_atlas","project_atlas"]},
                "runner":{"hand":vec!["sure_gamble";6],"tags":1}
            }),
        );
        resolve(&mut b);
        let g = &b.game;
        assert_eq!(g.run.is_none(), e.end, "{print}");
        assert_eq!(g.corp.credits, 16 + e.corp, "{print}");
        assert_eq!(g.runner.credits, 16 + e.credits, "{print}");
        assert_eq!(g.runner.tags, 1 + e.tags, "{print}");
        assert_eq!(g.runner.core, e.core, "{print}");
        assert_eq!(
            g.runner.hand.len(),
            6usize.checked_add_signed(e.hand).unwrap(),
            "{print}"
        );
        assert_eq!(
            g.runner.clicks,
            3u8.checked_add_signed(e.click).unwrap(),
            "{print}"
        );
        assert_eq!(
            g.runner.deck.len(),
            7usize.checked_add_signed(e.stack).unwrap(),
            "{print}"
        );
        if matches!(
            print,
            "aimor" | "data_mine" | "special_offer" | "universal_connectivity_fee" | "vicsek"
        ) {
            assert!(pile(&g.corp.discard).contains(&print), "{print}");
        }
    }
}

#[test]
fn live_rows_count_installations_hq_points_counters_and_publicity() {
    for (print, n) in [
        ("ashigaru", 4),
        ("blockchain", 3),
        ("echo", 2),
        ("envelopment", 3),
        ("hive", 3),
        ("next_silver", 2),
        ("tour_guide", 1),
        ("tyrant", 2),
        ("woodcutter", 2),
    ] {
        let mut b = attack(
            json!({"id":print,"counters":{"power":2,"advancement":2}}),
            json!({
                "inner":["next_bronze"],
                "neighbors":[{"id":"remote1","root":[{"id":"pad_campaign","rezzed":true}]}],
                "corp":{"scored":["project_atlas"],"discard":["hedge_fund","hedge_fund"]}
            }),
        );
        assert_eq!(b.game.run.as_ref().unwrap().subs.len(), n, "{print}");
        resolve(&mut b);
        assert_eq!(b.game.run.is_some(), print == "woodcutter", "{print}");
        if print == "blockchain" {
            assert_eq!(b.game.corp.credits, 18);
            assert_eq!(b.game.runner.credits, 14);
        }
        if print == "woodcutter" {
            assert_eq!(b.game.runner.hand.len(), 3);
        }
    }
    let mut b = attack(json!("envelopment"), json!({}));
    resolve(&mut b);
    assert!(hq(&b).is_empty());
    let mut b = Board::open(position(json!("ireress"), json!({}), Runner));
    b.game.bad_pub = 2;
    b.until_action();
    b.run("hq");
    assert_eq!(b.game.run.as_ref().unwrap().subs.len(), 2);
    resolve(&mut b);
    assert_eq!(b.game.runner.credits, 14);
}

#[test]
fn mausolus_replaces_all_three_effects_at_three_advancements() {
    for n in [2, 3] {
        let mut b = attack(
            json!({"id":"mausolus","counters":{"advancement":n}}),
            json!({}),
        );
        resolve(&mut b);
        assert_eq!(b.game.corp.credits, if n == 3 { 19 } else { 17 });
        assert_eq!(b.game.runner.hand.len(), if n == 3 { 2 } else { 4 });
        assert_eq!(b.game.runner.tags, 1);
        assert_eq!(b.game.run.is_none(), n == 3);
    }
}

#[test]
fn next_opal_and_scatter_field_install_the_selected_hq_ice() {
    for print in ["next_opal", "scatter_field"] {
        let mut b = attack(json!(print), json!({}));
        choose(&mut b, "ice_wall");
        choose(&mut b, "rd");
        resolve(&mut b);
        assert_eq!(b.game.server("rd").unwrap().ice[0].id.name(), "ice_wall");
        assert_eq!(b.game.run.is_none(), print == "scatter_field");
    }
}

#[test]
fn a_current_adds_an_end_run_row_to_news_hound() {
    let mut b = Board::open(position(
        json!("news_hound"),
        json!({"runner":{"hand":["employee_strike"]}}),
        Runner,
    ));
    b.until_action();
    b.choose(|a| a["id"] == "employee_strike" && a["kind"] == "play");
    b.run("hq");
    resolve(&mut b);
    assert_eq!(b.game.runner.tags, 1);
    assert!(b.game.run.is_none());
}

#[test]
fn encounter_restrictions_survive_movement_for_their_printed_duration() {
    for print in [
        "excalibur",
        "lockdown",
        "gyri_labyrinth",
        "hudson_1_0",
        "interrupt_0",
        "rsvp",
        "whirlpool",
        "inazuma",
    ] {
        let mut b = attack(json!(print), json!({"inner":["ice_wall"]}));
        resolve(&mut b);
        let g = &b.game;
        let r = g.run.as_ref().unwrap();
        assert_eq!(r.phase, Window::Movement);
        match print {
            "excalibur" => assert!(g.runner_state.turn_effects.runs_blocked),
            "lockdown" => assert!(g.runner_state.turn_effects.draw_blocked),
            "gyri_labyrinth" => {
                assert_eq!(g.runner_state.hand_penalty, 2);
                assert_eq!(crate::runner::hand_size(g), 3);
            }
            "hudson_1_0" => assert_eq!(r.run_effects().access_limit, Some(1)),
            "interrupt_0" => assert_eq!(r.run_effects().breaker_tax, 2),
            "rsvp" => assert!(r.run_effects().no_spend),
            "whirlpool" => assert!(r.run_effects().no_jack_out),
            "inazuma" => {
                assert!(r.jack_locked());
                // Check the actual break restriction on the next encounter.
                b.hold(Runner, "encounter-ice");
                b.kind("continue");
                assert_eq!(b.game.run.as_ref().unwrap().phase, Window::EncounterIce);
                assert!(
                    !b.offers()
                        .iter()
                        .any(|a| a["id"] == "corroder" && !a["breakQuote"].is_null())
                );
            }
            _ => unreachable!(),
        }
    }
}

#[test]
fn strength_and_stopping_effects_move_to_the_next_ice() {
    for (print, extra) in [("red_tape", 3), ("chum", 2), ("sensei", 0), ("marker", 0)] {
        let mut b = attack(json!(print), json!({"inner":["anemone"]}));
        resolve(&mut b);
        b.kind("continue");
        assert_eq!(
            strength(&b, 0),
            hq(&b)[0].id.card().strength.unwrap() + extra,
            "{print}"
        );
        resolve(&mut b);
        assert_eq!(b.game.run.is_none(), matches!(print, "sensei" | "marker"));
        assert_eq!(
            b.game.runner.hand.len(),
            if print == "chum" { 1 } else { 4 }
        );
    }
    let mut b = attack(
        json!("susanoo_no_mikoto"),
        json!({"neighbors":[{"id":"archives","ice":["ice_wall"]}]}),
    );
    b.kind("continue");
    assert_eq!(b.game.run.as_ref().unwrap().server, "archives");
    assert!(!b.offers().iter().any(|a| a["kind"] == "jack-out"));
}

#[test]
fn doubled_saisentan_deals_matching_net_damage_for_each_added_row() {
    let mut b = attack(
        json!("tl_dr"),
        json!({"inner":["saisentan"],"runner":{"hand":vec!["diesel";12]}}),
    );
    resolve(&mut b);
    b.kind("continue");
    pick_action(&mut b, |a| {
        matches!(
            a,
            crate::Action::CorpChoice(crate::corp_extra::orders::Choice::Type(crate::Kind::Event))
        )
    });
    assert_eq!(b.game.run.as_ref().unwrap().subs.len(), 6);
    resolve(&mut b);
    assert!(b.game.runner.hand.is_empty());
    assert!(b.game.run.is_some());
}
