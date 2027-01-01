//! Live values and granted instructions from tests/engine/auditIceValues.test.ts.
use super::*;

fn bonus(g: &Game, ice: Uid) -> i16 {
    run::strength(g, ice).unwrap() - piece(g, ice).id.card().strength.unwrap()
}

fn cost(g: &Game, ice: Uid) -> i16 {
    g.ice_rez_cost(piece(g, ice)).unwrap()
}

pub(super) fn count(g: &Game, ice: Uid) -> usize {
    run::live_subroutines(g, piece(g, ice)).count()
}

fn trash(g: &mut Game, uid: Uid) {
    g.trash(uid).unwrap();
    play(g, |_, _| None);
}

fn resolve(g: &mut Game, ice: Uid, index: usize) {
    fire(g, ice, index);
    play(g, |_, _| None);
}

#[test]
fn only_the_designated_server_increases_strength() {
    for (print, site, delta) in [
        ("palisade", "new", 2),
        ("turing", "new", 3),
        ("bathynomus", "archives", 3),
        ("crick", "archives", 3),
        ("gutenberg", "rd", 3),
        ("meru_mati", "hq", 3),
    ] {
        let mut g = table();
        for here in ["hq", "rd", "archives", "new"] {
            let ice = rez(&mut g, print, here);
            assert_eq!(
                bonus(&g, ice),
                if here == site { delta } else { 0 },
                "{print} {here}"
            );
        }
    }
}

#[test]
fn virtual_advancements_count_toward_strength_until_the_grid_leaves() {
    for print in [
        "colossus",
        "tree_line",
        "logjam",
        "hadrians_wall",
        "ice_wall",
        "shadow",
        "fire_wall",
        "akhet",
        "pharos",
    ] {
        let mut g = table();
        let ice = put(&mut g, print, "hq");
        assert!(g.advanceable(piece(&g, ice)));
        pay_rez(&mut g, ice, 0);
        let (without, with) = match print {
            "akhet" => (0, 3),
            "pharos" => (0, 5),
            _ => (2, 3),
        };
        g.piece_mut(ice).unwrap().advancement = 2;
        assert_eq!(bonus(&g, ice), without, "{print}");
        let grid = rez(&mut g, "satellite_grid", "hq");
        assert_eq!(bonus(&g, ice), with, "{print}");
        trash(&mut g, grid);
        assert_eq!(bonus(&g, ice), without, "{print}");
    }
}

#[test]
fn space_ice_costs_three_less_per_real_or_virtual_advancement() {
    for print in ["wormhole", "orion", "asteroid_belt", "nebula"] {
        let mut g = table();
        let ice = put(&mut g, print, "hq");
        assert!(g.advanceable(piece(&g, ice)));
        g.piece_mut(ice).unwrap().advancement = 1;
        let face = piece(&g, ice).id.card().cost.unwrap();
        assert_eq!(cost(&g, ice), face - 3);
        rez(&mut g, "satellite_grid", "hq");
        let before = g.corp.credits;
        let price = cost(&g, ice);
        pay_rez(&mut g, ice, price);
        assert_eq!(g.corp.credits, before - face + 6);
    }
}

#[test]
fn odd_advancement_counts_replace_the_printed_subtype() {
    for (print, original, changed) in [
        ("wendigo", "code gate", "barrier"),
        ("changeling", "barrier", "sentry"),
        ("lycan", "sentry", "code gate"),
    ] {
        let mut g = table();
        let ice = put(&mut g, print, "hq");
        assert!(g.advanceable(piece(&g, ice)));
        pay_rez(&mut g, ice, 0);
        for n in 1..=3 {
            g.piece_mut(ice).unwrap().advancement = n;
            assert_eq!(g.ice_has_type(piece(&g, ice), changed), n != 2);
            assert_eq!(g.ice_has_type(piece(&g, ice), original), n == 2);
        }
    }
}

#[test]
fn free_rez_still_gives_bad_publicity_subject_to_location() {
    for print in [
        "trebuchet",
        "swarm",
        "shinobi",
        "checkpoint",
        "bulwark",
        "grim",
        "muckraker",
        "fenris",
        "grubber",
    ] {
        let mut g = table();
        for here in ["hq", "new"] {
            let before = g.bad_pub;
            rez(&mut g, print, here);
            assert_eq!(
                g.bad_pub - before,
                u8::from(print != "grubber" || here == "hq"),
                "{print} {here}"
            );
        }
    }
}

#[test]
fn strength_tracks_other_ice_the_outermost_layer_and_total_depth() {
    let mut g = table();
    let scatter = rez(&mut g, "scatter_field", "hq");
    assert_eq!(bonus(&g, scatter), 4);
    let seidr = rez(&mut g, "seidr_adaptive_barrier", "hq");
    assert_eq!(bonus(&g, scatter), 0);
    let wall = rez(&mut g, "curtain_wall", "hq");
    assert_eq!(bonus(&g, wall), 4);
    let other = put(&mut g, "ice_wall", "hq");
    assert_eq!(bonus(&g, wall), 0);
    assert_eq!(bonus(&g, seidr), 4);
    trash(&mut g, other);
    assert_eq!(bonus(&g, wall), 4);
    assert_eq!(bonus(&g, seidr), 3);
}

#[test]
fn a_variable_arrow_can_be_fired_separately_after_rez() {
    for print in ["swarm", "masvingo", "tyrant", "woodcutter", "salvage"] {
        let mut g = table();
        let ice = put(&mut g, print, "hq");
        g.piece_mut(ice).unwrap().advancement = 2;
        assert_eq!(
            g.advanceable(piece(&g, ice)),
            matches!(print, "swarm" | "masvingo")
        );
        assert_eq!(count(&g, ice), 0, "{print}");
        pay_rez(&mut g, ice, 0);
        assert!(g.advanceable(piece(&g, ice)));
        assert_eq!(
            count(&g, ice),
            if print == "masvingo" { 3 } else { 2 },
            "{print}"
        );
        let tool = put(&mut g, "corroder", "");
        let card = add(&mut g, "sure_gamble");
        encounter(&mut g, ice);
        g.runner.credits = 0;
        resolve(&mut g, ice, 1);
        assert_eq!(
            g.run.is_none(),
            matches!(print, "masvingo" | "tyrant"),
            "{print}"
        );
        assert!(
            if print == "woodcutter" {
                &g.runner.discard
            } else {
                &g.runner.hand
            }
            .iter()
            .any(|p| p.uid == card)
        );
        assert_eq!(g.runner.tags, u16::from(print == "salvage"));
        assert!(
            if print == "swarm" {
                &g.runner.discard
            } else {
                &g.rig
            }
            .iter()
            .any(|p| p.uid == tool)
        );
    }
}

fn operation(g: &mut Game, print: &str) {
    let uid = add(g, print);
    g.play_operation(uid).unwrap();
    play(g, |_, _| None);
}

fn tagged_connection(g: &mut Game) -> Uid {
    let uid = put(g, "kati_jones", "");
    operation(g, "mca_informant");
    uid
}

#[test]
fn conditional_tag_on_a_connection_expires_with_its_host() {
    let mut g = table();
    let connection = tagged_connection(&mut g);
    let [overload, resistor, cap, hydra] =
        ["information_overload", "resistor", "capacitor", "hydra"].map(|p| rez(&mut g, p, "hq"));
    encounter(&mut g, hydra);
    assert_eq!(g.runner.tags, 0);
    assert_eq!(run::strength(&g, resistor), Some(1));
    assert_eq!(bonus(&g, cap), 2);
    assert_eq!(count(&g, overload), 1);
    let before = g.corp.credits;
    resolve(&mut g, cap, 0);
    assert_eq!(g.corp.credits, before + 1);
    resolve(&mut g, hydra, 1);
    assert_eq!(g.corp.credits, before + 6);
    resolve(&mut g, overload, 0);
    assert!(g.runner.discard.iter().any(|p| p.uid == connection));
    assert_eq!(run::strength(&g, resistor), Some(0));
    assert_eq!(count(&g, overload), 0);
    resolve(&mut g, hydra, 1);
    assert_eq!(g.runner.tags, 1);
    assert_eq!(g.corp.credits, before + 6);
}

#[test]
fn paparazzi_enables_the_full_connectivity_fee_without_increasing_tag_totals() {
    for keep in [true, false] {
        let mut g = table();
        let resource = put(&mut g, "paparazzi", "");
        let [fee, doom, overload] = [
            "universal_connectivity_fee",
            "doomscroll",
            "information_overload",
        ]
        .map(|print| rez(&mut g, print, "hq"));
        add(&mut g, "sure_gamble");
        add(&mut g, "sure_gamble");
        encounter(&mut g, fee);
        if !keep {
            trash(&mut g, resource);
        }
        let mut g = restore(&g);
        assert_eq!(g.is_tagged(), keep);
        assert_eq!(g.effective_tags(), 0);
        assert_eq!(count(&g, overload), 0);
        g.runner.tags = 1;
        resolve(&mut g, doom, 2);
        assert_eq!(g.runner.hand.len(), 2);
        g.runner.tags = 0;
        let before = g.runner.credits;
        resolve(&mut g, fee, 0);
        assert_eq!(g.runner.credits, if keep { 0 } else { before - 1 });
        assert_eq!(g.corp.discard.iter().any(|p| p.uid == fee), keep);
        assert_eq!(g.runner.tags, 0);
    }
}

#[test]
fn a_large_tag_total_survives_hardware_and_ice_modifiers() {
    let mut g = table();
    put(&mut g, "obelus", "");
    let ice = rez(&mut g, "resistor", "hq");
    g.runner.tags = 255;
    tagged_connection(&mut g);
    assert_eq!(run::strength(&g, ice), Some(256));
    assert_eq!(g.hand_limit(Runner), 261);
    g.runner.tags = 40_000;
    let g = restore(&g);
    assert_eq!(g.runner.tags, 40_000);
    assert_eq!(g.effective_tags(), 40_001);
    assert_eq!(run::strength(&g, ice), Some(i16::MAX));
    assert_eq!(g.hand_limit(Runner), i16::MAX as usize);
}

#[test]
fn effective_tags_include_the_connection_and_vicsek_snapshots_before_damage() {
    let mut g = table();
    tagged_connection(&mut g);
    for _ in 0..8 {
        add(&mut g, "sure_gamble");
    }
    let [doom, thoth, vicsek] = ["doomscroll", "thoth", "vicsek"].map(|p| rez(&mut g, p, "hq"));
    encounter(&mut g, doom);
    resolve(&mut g, doom, 2);
    assert_eq!(g.runner.hand.len(), 8);
    g.runner.tags = 1;
    resolve(&mut g, doom, 2);
    assert_eq!(g.runner.hand.len(), 6);
    resolve(&mut g, thoth, 0);
    assert_eq!(g.runner.hand.len(), 4);
    let before = g.runner.credits;
    resolve(&mut g, thoth, 1);
    assert_eq!(g.runner.credits, before - 2);
    resolve(&mut g, vicsek, 0);
    assert_eq!(g.runner.hand.len(), 2);
    assert_eq!(g.runner.tags, 3);
}

#[test]
fn starlit_knight_snapshots_effective_tags_for_the_run() {
    let mut g = table();
    tagged_connection(&mut g);
    g.corp.points = 4;
    g.runner.tags = 1;
    let ice = rez(&mut g, "starlit_knight", "hq");
    let original = count(&g, ice);
    approach(&mut g, "hq");
    drive(&mut g, |g| at(g, Window::EncounterIce), |_, _| None);
    let mut passing = restore(&g);
    for row in &mut passing.run.as_mut().unwrap().subs {
        row.broken = true;
    }
    drive(&mut passing, |g| at(g, Window::Movement), |_, _| None);
    passing.runner.tags = 4;
    assert_eq!(count(&passing, ice), original + 2);

    let rows = &mut g.run.as_mut().unwrap().subs;
    assert_eq!(rows.len(), original + 2);
    for row in rows.iter_mut().take(original + 1) {
        row.broken = true;
    }
    assert_eq!(count(&g, ice), original + 2);
    drive(&mut g, ended, |_, _| None);
    assert!(ended(&g));
    g.run = None;
    assert_eq!(count(&g, ice), original);
}

#[test]
fn loki_inherits_run_subtypes_and_respects_the_odd_advance_replacement() {
    let mut g = table();
    let ice = rez(&mut g, "loki", "hq");
    let donor = rez(&mut g, "changeling", "rd");
    g.piece_mut(donor).unwrap().advancement = 1;
    approach(&mut g, "hq");
    g.run
        .as_mut()
        .unwrap()
        .run_effects_mut()
        .run_types
        .push((donor, "grail".into()));
    drive(
        &mut g,
        |g| at(g, Window::EncounterIce),
        |_, a| {
            a.contains(&Action::Select(donor))
                .then_some(Action::Select(donor))
        },
    );
    for (name, has) in [("grail", true), ("sentry", true), ("barrier", false)] {
        assert_eq!(g.ice_has_type(piece(&g, ice), name), has, "{name}");
    }
    drive(&mut g, ended, |_, _| None);
    assert!(ended(&g));
    g.run = None;
    assert!(!g.ice_has_type(piece(&g, ice), "grail"));
}

#[test]
fn next_counts_only_rezzed_ice_across_all_servers() {
    let mut g = table();
    let bronze = rez(&mut g, "next_bronze", "hq");
    let gold = rez(&mut g, "next_gold", "rd");
    let silver = put(&mut g, "next_silver", "hq");
    let opal = put(&mut g, "next_opal", "archives");
    assert_eq!(run::strength(&g, bronze), Some(2));
    assert_eq!(count(&g, opal), 0);
    assert_eq!(count(&g, silver), 0);
    pay_rez(&mut g, opal, 0);
    pay_rez(&mut g, silver, 0);
    assert_eq!(run::strength(&g, bronze), Some(4));
    assert_eq!(count(&g, opal), 4);
    assert_eq!(count(&g, silver), 4);
    encounter(&mut g, opal);
    let asset = add(&mut g, "pad_campaign");
    resolve(&mut g, opal, 0);
    assert!(g.installed().any(|p| p.uid == asset));
    for _ in 0..5 {
        add(&mut g, "sure_gamble");
    }
    resolve(&mut g, gold, 0);
    assert_eq!(g.runner.hand.len(), 1);
    resolve(&mut g, silver, 3);
    assert!(ended(&g));
}

#[test]
fn iq_and_ashigaru_track_new_draws_after_rez() {
    let mut g = table();
    let ashigaru = rez(&mut g, "ashigaru", "hq");
    let iq = put(&mut g, "iq", "hq");
    add(&mut g, "hedge_fund");
    let before = g.corp.credits;
    let price = cost(&g, iq);
    pay_rez(&mut g, iq, price);
    assert_eq!(g.corp.credits, before - 1);
    assert_eq!(run::strength(&g, iq), Some(1));
    g.draw(Corp, 2).unwrap();
    play(&mut g, |_, _| None);
    assert_eq!(run::strength(&g, iq), Some(3));
    encounter(&mut g, ashigaru);
    assert_eq!(count(&g, ashigaru), 3);
    resolve(&mut g, ashigaru, 2);
    assert!(ended(&g));
}

#[test]
fn tour_guide_counts_active_assets_but_omits_upgrades() {
    let mut g = table();
    let ice = rez(&mut g, "tour_guide", "hq");
    let asset = put(&mut g, "pad_campaign", "new");
    rez(&mut g, "satellite_grid", "hq");
    assert_eq!(count(&g, ice), 0);
    pay_rez(&mut g, asset, 0);
    encounter(&mut g, ice);
    assert_eq!(count(&g, ice), 1);
    resolve(&mut g, ice, 0);
    assert!(ended(&g));
}

#[test]
fn hive_and_ireress_apply_points_and_bad_publicity_modifiers_only_after_rez() {
    let mut g = table();
    let hive = put(&mut g, "hive", "hq");
    let ire = put(&mut g, "ireress", "hq");
    g.corp.points = 3;
    g.bad_pub = 2;
    assert_eq!(count(&g, hive), 5);
    assert_eq!(count(&g, ire), 0);
    pay_rez(&mut g, hive, 0);
    pay_rez(&mut g, ire, 0);
    assert_eq!(count(&g, hive), 2);
    assert_eq!(count(&g, ire), 2);
    encounter(&mut g, ire);
    for i in 0..2 {
        resolve(&mut g, ire, i);
    }
    assert_eq!(g.runner.credits, 28);
}

#[test]
fn blockchain_inserts_one_transfer_per_faceup_transaction_pair() {
    let mut g = table();
    let ice = put(&mut g, "blockchain", "hq");
    for i in 0..4 {
        let mut card = g.create_copy(id("hedge_fund").unwrap()).unwrap();
        card.faceup = i > 0;
        g.corp.discard.push(card);
    }
    assert_eq!(count(&g, ice), 2);
    pay_rez(&mut g, ice, 0);
    encounter(&mut g, ice);
    assert_eq!(count(&g, ice), 3);
    let before = g.corp.credits;
    for i in 0..2 {
        resolve(&mut g, ice, i);
        assert_eq!(g.corp.credits, before + i as i16 + 1);
        assert_eq!(g.runner.credits, 29 - i as i16);
    }
    resolve(&mut g, ice, 2);
    assert!(ended(&g));
}

#[test]
fn news_hound_gets_the_current_row_only_after_rez() {
    let mut g = table();
    let ice = put(&mut g, "news_hound", "hq");
    operation(&mut g, "enhanced_login_protocol");
    assert_eq!(count(&g, ice), 1);
    pay_rez(&mut g, ice, 0);
    encounter(&mut g, ice);
    assert_eq!(count(&g, ice), 2);
    resolve(&mut g, ice, 1);
    assert!(ended(&g));
}

#[test]
fn surveyor_counts_unrezzed_ice_on_its_own_server_for_both_traces() {
    let mut g = table();
    let ice = rez(&mut g, "surveyor", "hq");
    put(&mut g, "ice_wall", "hq");
    put(&mut g, "ice_wall", "rd");
    assert_eq!(run::strength(&g, ice), Some(4));
    encounter(&mut g, ice);
    for i in 0..2 {
        for bid in [4, 3] {
            fire(&mut g, ice, i);
            play(&mut g, |g, _| {
                Some(Action::Bid(if g.side == Runner { bid } else { 0 }))
            });
            assert_eq!(g.runner.tags, if bid == 4 { i as u16 * 2 } else { 2 });
            assert_eq!(ended(&g), bid == 3 && i == 1);
        }
    }
}

#[test]
fn installed_program_subtypes_affect_strength_until_trashed() {
    let mut g = table();
    let trio = ["hagen", "wraparound", "conundrum"].map(|p| rez(&mut g, p, "hq"));
    let bonuses = |g: &Game| trio.map(|uid| bonus(g, uid));
    assert_eq!(bonuses(&g), [0, 7, 0]);
    let ai = put(&mut g, "crypsis", "");
    assert_eq!(bonuses(&g), [-1, 7, 3]);
    put(&mut g, "corroder", "");
    assert_eq!(bonuses(&g), [-2, 0, 3]);
    resolve(&mut g, trio[0], 0);
    assert!(g.runner.discard.iter().any(|p| p.uid == ai));
    assert_eq!(bonuses(&g), [-1, 0, 0]);
}

#[test]
fn self_granted_rows_survive_movement_restore_copy_and_a_second_encounter() {
    for (print, template) in [
        ("brainstorm", "brainstorm"),
        ("komainu", "komainu"),
        ("reboot_komainu", "komainu"),
    ] {
        let mut g = table();
        let ice = rez(&mut g, print, "hq");
        let loki = rez(&mut g, "loki", "rd");
        let rows = |g: &Game| {
            crate::view::stats::sample(g)
                .into_iter()
                .find(|card| card.card.uid == ice)
                .unwrap()
                .rows
                .unwrap()
        };
        let before = rows(&g);
        for _ in 0..2 {
            add(&mut g, "sure_gamble");
        }
        approach(&mut g, "hq");
        drive(&mut g, |g| at(g, Window::EncounterIce), |_, _| None);
        let run = g.run.as_ref().unwrap();
        let first = [run.row_id(0).unwrap(), run.row_id(1).unwrap()];
        assert_ne!(first[0], first[1]);
        // Both new rows share the named instruction. Its source is
        // independent of the edition and of the two encounter row IDs.
        assert_eq!(
            rows(&g).changed_grant(&before, piece(&g, ice).id),
            Some(id(template).unwrap())
        );
        drive(&mut g, |g| at(g, Window::Movement), |_, _| None);
        assert!(g.runner.hand.is_empty());
        assert_eq!(count(&g, ice), 2);
        let mut g = restore(&g);
        run::inherit(&mut g, loki, ice).unwrap();
        assert_eq!(count(&g, loki), 3);
        add(&mut g, "sure_gamble");
        run::encounter_ice(&mut g, ice).unwrap();
        g.settle().unwrap();
        assert!(at(&g, Window::EncounterIce));
        let run = g.run.as_ref().unwrap();
        assert_eq!(run.subs.len(), 3);
        for (i, row) in run.subs.iter().enumerate() {
            assert!(!row.broken && !row.fired);
            assert!(!first.contains(&run.row_id(i).unwrap()));
        }
        // The borrowed instructions were captured before the new grant.
        assert_eq!(count(&g, loki), 3);
        let mut g = restore(&g);
        g.run = None;
        assert_eq!(count(&g, ice), 0);
        assert_eq!(count(&g, loki), 1);
    }
}

#[test]
fn an_empty_encounter_reaches_full_break_without_crediting_a_breaker() {
    let mut g = table();
    let ice = rez(&mut g, "komainu", "hq");
    let golden = put(&mut g, "golden", "");
    let tool = put(&mut g, "crescentus", "");
    approach(&mut g, "hq");
    drive(&mut g, |g| at(g, Window::EncounterIce), |_, _| None);
    let run = g.run.as_ref().unwrap();
    assert!(run.subs.is_empty());
    assert!(run.fully_broken());
    for mut branch in [g.clone(), restore(&g)] {
        let activate = |uid| Action::Ability { uid, index: 0 };
        assert!(!branch.actions().contains(&activate(golden)));
        assert!(branch.actions().contains(&activate(tool)));
        branch.apply(activate(tool)).unwrap();
        assert!(!piece(&branch, ice).rezzed);
        assert!(branch.runner.discard.iter().any(|p| p.uid == tool));
        assert_eq!(branch.runner.credits, 30);
    }
}
