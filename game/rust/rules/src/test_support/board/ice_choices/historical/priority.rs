//! tests/engine/corpIcePriority.test.ts. Pass only what the production policy
//! authorizes, keeping consent for an explicit pass separate from automation.
use super::*;
use crate::priority::{self, Decision, Mode, Opening, Pause};

fn jinteki() -> Game {
    let mut g = table();
    g.corp.identity.id = crate::id("jinteki_restoring_humanity").unwrap();
    g.formats = ["standard".into(), "standard".into()];
    g.manual_windows = [false; 2];
    g
}
fn remote(g: &mut Game, card: &str) -> (String, Uid) {
    let uid = put(g, card, "new");
    let site = g.servers.iter().find(|s| has(&s.root, uid)).unwrap();
    (site.id.clone(), uid)
}
#[derive(Debug)]
struct Offer {
    window: &'static str,
    actions: Vec<Action>,
    pause: Option<Pause>,
}
impl Offer {
    fn has(&self, card: Uid) -> bool {
        self.actions
            .iter()
            .any(|a| matches!(a,Action::Ability{uid,..}|Action::Rez{uid,..}if *uid==card))
    }
}
#[derive(Default)]
struct Policy {
    approach: Mode,
    hold: bool,
    rez: bool,
    gain: Option<Uid>,
}
fn windows(offers: &[Offer]) -> Vec<&'static str> {
    offers.iter().map(|o| o.window).collect()
}

#[track_caller]
fn run_to_end(g: &mut Game, server: &str, test: Policy) -> Vec<Offer> {
    approach(g, server);
    let mut seen = vec![];
    let mut held = false;
    for _ in 0..192 {
        if g.run.is_none() {
            return seen;
        }
        let actions = g.actions();
        let mut choice = None;
        if let Some(window) = g.window() {
            let corp = g.side == Corp;
            let at_ice = window == "approach-ice";
            let mode = if corp && held {
                Mode::Always
            } else if at_ice && corp {
                test.approach
            } else if at_ice && test.gain.is_some() {
                Mode::Always
            } else {
                Mode::Smart
            };
            match priority::policy(g, &actions, mode, true) {
                Decision::Pass(i) => {
                    g.apply_automatic(actions[i].clone()).unwrap();
                    continue;
                }
                Decision::Combine(responder) => {
                    g.combine_with(responder).unwrap();
                    continue;
                }
                Decision::Stop => {}
            }
            if corp {
                let opening = if held {
                    Opening::Held
                } else {
                    Opening::Policy(mode)
                };
                let pause = priority::pause(g, &actions, opening);
                seen.push(Offer {
                    window,
                    actions: actions.clone(),
                    pause,
                });
                held = test.hold && window == "initiation";
                if test.rez && at_ice {
                    choice=actions.iter().find(|a|matches!(a,Action::Rez{uid,..} if Some(*uid)==g.run.as_ref().unwrap().ice)).cloned();
                }
            } else if at_ice {
                choice = actions
                    .iter()
                    .find(|a| matches!(a,Action::Ability{uid,..} if Some(*uid)==test.gain))
                    .cloned();
            }
        }
        let a = choice
            .or_else(|| {
                actions
                    .iter()
                    .find(|a| matches!(a, Action::Encounter(Choice::FullBreak { .. })))
                    .cloned()
            })
            .or_else(|| {
                actions
                    .contains(&Action::Continue)
                    .then_some(Action::Continue)
            })
            .or_else(|| {
                actions
                    .contains(&Action::Encounter(Choice::Leave))
                    .then_some(Action::Encounter(Choice::Leave))
            })
            .or_else(|| decline(&actions))
            .or_else(|| actions.first().cloned())
            .unwrap();
        g.apply(a).unwrap();
    }
    panic!(
        "unsettled run at {:?} after {:?}",
        g.actions(),
        windows(&seen)
    );
}

fn yagi(g: &mut Game, target: &str) -> Uid {
    let uid = score(g, "project_yagi_uda");
    g.piece_mut(uid).unwrap().agenda = 1;
    add(g, target);
    uid
}

// corpIcePriority:24
#[test]
fn declining_yagi_covers_the_next_ice_but_never_a_new_toll() {
    for hand in ["hedge_fund", "diviner"] {
        for mic in [false, true] {
            let mut g = jinteki();
            let (site, _) = remote(&mut g, "superconducting_hub");
            rez(&mut g, "palisade", &site);
            rez(&mut g, if mic { "m_i_c" } else { "palisade" }, &site);
            let swap = yagi(&mut g, hand);
            put(&mut g, "makler", "");
            put(&mut g, "unity", "");
            let offers = run_to_end(&mut g, &site, Policy::default());
            let expected: &[_] = if mic {
                &[
                    "initiation",
                    "encounter-ice",
                    "inward",
                    "encounter-ice",
                    "approach-server",
                ]
            } else {
                &["initiation", "inward", "approach-server"]
            };
            assert_eq!(windows(&offers), expected, "{hand} mic={mic}");
            for d in offers {
                assert_eq!(d.has(swap), hand == "diviner", "{d:?}");
            }
            assert!(g.this_turn.successful.servers().contains(&site));
        }
    }
}

// corpIcePriority:43
#[test]
fn a_forced_second_approach_preserves_the_same_swap_across_restore() {
    let mut g = jinteki();
    let (site, _) = remote(&mut g, "superconducting_hub");
    rez(&mut g, "palisade", &site);
    let swap = yagi(&mut g, "diviner");
    approach(&mut g, &site);
    drive(
        &mut g,
        |g| g.side == Corp && g.window() == Some("initiation"),
        |_, _| None,
    );
    assert_eq!(
        priority::policy(&g, &g.actions(), Mode::Smart, true),
        Decision::Stop
    );
    g.apply(Action::Continue).unwrap();
    drive(
        &mut g,
        |g| g.side == Corp && g.window() == Some("approach-ice"),
        |_, _| None,
    );
    assert_eq!(
        priority::policy(&g, &g.actions(), Mode::Always, true),
        Decision::Stop
    );
    let mut resumed = restore(&g);
    assert_eq!(projection(&g, Corp), projection(&resumed, Corp));
    assert!(
        resumed
            .actions()
            .iter()
            .any(|a| matches!(a,Action::Ability{uid,..} if *uid==swap))
    );
    resumed.apply(Action::Continue).unwrap();
    assert_eq!(resumed.side, Runner);
    assert_eq!(resumed.window(), Some("encounter-ice"));
}

// corpIcePriority:66
#[test]
fn approach_reopens_only_for_an_ability_local_mitra_or_explicit_stop() {
    for mode in ["ability", "mitra", "offsite", "always", "able", "hold"] {
        let mut g = jinteki();
        let (site, _) = remote(&mut g, "superconducting_hub");
        rez(&mut g, "palisade", &site);
        yagi(&mut g, "diviner");
        if matches!(mode, "mitra" | "offsite") {
            rez(
                &mut g,
                "mitra_aman",
                if mode == "mitra" { &site } else { "new" },
            );
        }
        let options = Policy {
            gain: (mode == "ability").then(|| put(&mut g, "no_free_lunch", "")),
            hold: mode == "hold",
            approach: match mode {
                "always" => Mode::Always,
                "able" => Mode::Able,
                _ => Mode::Smart,
            },
            ..Default::default()
        };
        let offers = run_to_end(&mut g, &site, options);
        let expected: &[_] = if mode == "offsite" {
            &["initiation"]
        } else {
            &["initiation", "approach-ice"]
        };
        assert_eq!(windows(&offers), expected, "{mode}");
    }
}

// corpIcePriority:90
#[test]
fn mitra_is_available_before_the_facedown_ice_and_cannot_consume_its_rez_window() {
    let mut g = jinteki();
    let (site, root) = remote(&mut g, "mitra_aman");
    let wall = put(&mut g, "palisade", &site);
    let seen = run_to_end(&mut g, &site, Policy::default());
    assert_eq!(
        windows(&seen),
        ["initiation", "approach-ice", "approach-server"]
    );
    assert!(seen[0].has(root));
    assert!(!seen[0].has(wall));
    assert!(seen[1].has(wall));
}

// corpIcePriority:101
#[test]
fn teaching_pools_stop_for_true_ice_and_remote_rez_decisions() {
    for pool in ["starter", "boosted"] {
        let mut g = table();
        g.manual_windows = [false; 2];
        g.formats = [pool.into(), pool.into()];
        g.corp.credits = 15;
        g.runner.credits = 15;
        let (site, hub) = remote(&mut g, "superconducting_hub");
        put(&mut g, "cleaver", "");
        put(&mut g, "carmen", "");
        let inner = put(&mut g, "palisade", &site);
        let outer = put(&mut g, "palisade", &site);
        let rez = || Policy {
            rez: true,
            ..Default::default()
        };
        let first = run_to_end(&mut g, &site, rez());
        assert_eq!(
            windows(&first),
            ["approach-ice", "approach-ice", "approach-server"],
            "{pool}"
        );
        assert!(first[0].has(outer) && first[1].has(inner));
        if g.installed().any(|p| p.uid == hub) {
            g.take(hub).unwrap();
        }
        put(&mut g, "offworld_office", &site);
        assert_eq!(
            windows(&run_to_end(&mut g, &site, Policy::default())),
            ["approach-server"]
        );
        put(&mut g, "nico_campaign", "new");
        let tithe = put(&mut g, "tithe", "hq");
        let bran = put(&mut g, "bran_1_0", "hq");
        g.corp.credits = 15;
        g.runner.credits = 24;
        let hq = run_to_end(&mut g, "hq", rez());
        assert_eq!(windows(&hq), ["approach-ice", "approach-ice"]);
        assert!(hq[0].has(bran) && hq[1].has(tithe));
    }
}

// corpIcePriority:131
#[test]
fn prana_bluff_accounts_for_post_rez_funds_including_hosted_credits() {
    for card in ["prana_condenser", "superconducting_hub"] {
        for funds in ["none", "pool", "hosted"] {
            let mut g = jinteki();
            let (site, hidden) = remote(&mut g, card);
            if funds == "hosted" {
                rez(&mut g, "mahkota_langit_grid", &site);
            }
            put(&mut g, "tithe", "hq");
            put(&mut g, "carmen", "");
            g.corp.credits = if funds == "pool" { 2 } else { 1 };
            let seen = run_to_end(
                &mut g,
                "hq",
                Policy {
                    rez: true,
                    ..Default::default()
                },
            );
            if funds == "none" {
                assert_eq!(windows(&seen), ["approach-ice"], "{card} {funds}");
            } else {
                assert_eq!(
                    windows(&seen),
                    ["approach-ice", "approach-ice"],
                    "{card} {funds}"
                );
                assert_eq!(seen[1].pause, Some(Pause::Board));
                assert_eq!(seen[1].has(hidden), card == "prana_condenser");
            }
        }
    }
}

// corpIcePriority:148
#[test]
fn only_a_public_format_can_exclude_a_plausible_prana_or_mitra() {
    for format in [
        None,
        Some("system_gateway"),
        Some("core"),
        Some("startup"),
        Some("standard"),
        Some("open"),
    ] {
        let mut g = jinteki();
        if let Some(format) = format {
            g.formats = [format.into(), format.into()];
            g.announced = true;
        }
        g.corp.credits = 20;
        g.runner.credits = 20;
        let (site, _) = remote(&mut g, "nico_campaign");
        rez(&mut g, "palisade", &site);
        rez(&mut g, "tithe", "hq");
        put(&mut g, "cleaver", "");
        put(&mut g, "carmen", "");
        let prana: &[_] = if matches!(format, None | Some("standard" | "open")) {
            &["approach-ice"]
        } else {
            &[]
        };
        let mitra: &[_] = if format == Some("system_gateway") {
            &["approach-server"]
        } else {
            &["initiation", "approach-server"]
        };
        assert_eq!(
            windows(&run_to_end(&mut g, "hq", Policy::default())),
            prana,
            "{format:?}"
        );
        assert_eq!(
            windows(&run_to_end(&mut g, &site, Policy::default())),
            mitra,
            "{format:?}"
        );
    }
}
