//! Runner choices from the independent starter and boosted deck comparisons.
//! Tests control the deal, while the pilot sees only its own seat.
use super::*;

#[test]
fn medium_draws_before_checking_a_new_facedown_card_even_outside_jinteki() {
    for hidden in ["offworld_office", "urtica_cipher"] {
        for grip in [0, 1, 2] {
            let mut p = pilot(
                "starter-runner",
                json!({
                    "corp": {"credits": 10},
                    "runner": {"credits": 1, "hand": vec!["carmen";grip]},
                    "servers": [{"id": "remote1", "root": [{"id": hidden, "rezzed": false}]}]
                }),
            );
            p.level = 1;
            let picked = p.pick();
            if grip < 2 {
                assert_eq!(picked.kind, "draw", "{grip} {hidden}: {picked:?}");
            } else {
                assert_eq!(
                    picked.server.as_deref(),
                    Some("remote1"),
                    "{grip} {hidden}: {picked:?}"
                );
            }
        }
    }
}

#[test]
fn an_easy_runner_values_a_draw_over_spending_the_last_click_on_cleared_archives() {
    let mut p = pilot(
        "boosted-runner",
        json!({
            "clicks": 1,
            "runner": {"credits": 5, "hand": ["conduit", "carmen"], "scored": ["orbital_superiority"]},
            "corp": {
                "credits": 3,
                "discard": ["hedge_fund", "urtica_cipher", "predictive_planogram", "regolith_mining_license"],
                "scored": ["superconducting_hub", "send_a_message", "superconducting_hub"]
            },
            "rig": [
                "dzmz_optimizer", "cleaver", "carmen", "conduit",
                {"id": "red_team", "counters": {"credit": 9}}
            ],
            "servers": [{"id": "hq", "ice": ["bran_1_0"]}, {"id": "rd", "ice": ["palisade", "whitespace"]}]
        }),
    );
    p.game.goal = 7;
    p.level = 0;
    assert_eq!(p.pick().id, Some(id("red_team").unwrap()));
    // The previous remote disappeared on access. It no longer has a
    // server entry but its visit still counts against this turn's budget.
    p.memory.runs.prior_success_at(p.game.turn, "remote2");
    assert_eq!(p.pick().kind, "draw");
}

fn hard(format: &str, setup: Value, goal: i16) -> Pilot {
    let mut p = pilot(&format!("{format}-runner"), setup);
    p.opponent = registered(&format!("{format}-corp"));
    p.game.goal = goal;
    p
}

#[test]
fn refill_before_two_hq_attempts_when_the_contract_leaves_a_spare_click() {
    let mut stack = vec!["sure_gamble"; 15];
    stack[0] = "docklands_pass";
    let mut p = hard(
        "starter",
        json!({
            "runner": {
                "credits": 2,
                "hand": ["carmen"],
                "deck": stack,
                "scored": ["offworld_office", "send_a_message"],
                "discard": ["mayfly", "overclock", "jailbreak", "creative_commission"]
            },
            "corp": {
                "credits": 4,
                "deck": vec!["hedge_fund";4],
                "scored": ["superconducting_hub"],
                "hand": ["seamless_launch", "hedge_fund", "palisade", "offworld_office"],
                // The visible non-agendas leave enough prizes unlocated
                // to justify two attacks even on the less guarded pile.
                "discard": ["hedge_fund", "nico_campaign", "seamless_launch",
                    "hedge_fund", "nico_campaign", "regolith_mining_license", "regolith_mining_license",
                    "government_subsidy", "government_subsidy", "urtica_cipher", "manegarm_skunkworks"]
            },
            "rig": [
                {"id": "telework_contract", "counters": {"credit": 6}},
                {"id": "red_team", "counters": {"credit": 12}}
            ],
            "servers": [
                {"id": "rd", "ice": vec![json!({"id":"bran_1_0","rezzed":false});2]},
                {"id": "remote1", "ice": ["whitespace"]},
                {"id": "remote3", "root": [{"id": "urtica_cipher", "rezzed": false}]}
            ]
        }),
        6,
    );
    p.game.turn = 4;
    assert_eq!(p.step().id, Some(id("telework_contract").unwrap()));
    p.until_action();
    assert!(p.memory.runs.following(trace7_rules::cards::Central::Hq));
    assert_eq!(p.step().kind, "draw");
    assert_eq!(p.game.runner.clicks, 2);
    assert!(p.memory.runs.following(trace7_rules::cards::Central::Hq));
    p.until_action();
    // Only after the draw can one wider breach beat two blind trips.
    assert_eq!(p.step().id, Some(id("docklands_pass").unwrap()));
    p.until_action();
    assert_eq!(p.pick().server.as_deref(), Some("hq"));
}

// A route evaluated with a large hypothetical bank must still leave
// seven credits after Whitespace drains three. At six credits there is
// no basis for abandoning the contract for a speculative Cleaver draw.
#[test]
fn keep_the_last_contract_payout_when_a_new_fracter_cannot_cover_whitespace() {
    let mut p = hard(
        "starter",
        json!({
            "runner": {
                "credits": 3,
                "hand": ["carmen"],
                "deck": vec!["sure_gamble";14],
                "scored": ["offworld_office", "send_a_message"],
                "discard": ["mayfly", "overclock", "jailbreak", "creative_commission"]
            },
            "corp": {
                "credits": 4,
                "deck": vec!["hedge_fund";11],
                "scored": ["superconducting_hub"],
                "hand": ["hedge_fund", "seamless_launch"],
                "discard": ["hedge_fund", "nico_campaign", "seamless_launch"]
            },
            "rig": [
                {"id": "telework_contract", "counters": {"credit": 3}},
                {"id": "red_team", "counters": {"credit": 12}},
                "docklands_pass"
            ],
            "servers": [
                {"id": "hq", "ice": [{"id": "palisade", "rezzed": false}]},
                {"id": "rd", "ice": vec![json!({"id":"bran_1_0","rezzed":false});2]},
                {"id": "archives", "ice": [{"id": "karuna", "rezzed": false}]},
                {
                    "id": "remote1",
                    "ice": ["whitespace"],
                    "root": [{"id": "nico_campaign", "rezzed": false}]
                },
                {"id": "remote3", "root": [{"id": "urtica_cipher", "rezzed": false}]}
            ]
        }),
        6,
    );
    p.game.turn = 5;
    let picked = p.pick();
    assert_eq!(picked.kind, "ability");
    assert_eq!(picked.id, Some(id("telework_contract").unwrap()));
}

#[test]
fn a_live_fracter_alone_cannot_clear_a_pair_including_whitespace() {
    let mut p = hard(
        "starter",
        json!({
            "runner": {
                "credits": 7,
                "hand": ["carmen", "jailbreak", "mayfly"],
                "deck": vec!["sure_gamble";6],
                "discard": [
                    "sure_gamble", "telework_contract", "telework_contract", "tread_lightly",
                    "vrcation", "sure_gamble", "creative_commission", "verbal_plasticity", "unity",
                    "cleaver", "smartware_distributor"
                ]
            },
            "corp": {
                "credits": 23,
                "deck": vec!["hedge_fund";9],
                "hand": vec!["hedge_fund";5],
                "discard": [
                    "hedge_fund", "manegarm_skunkworks", "government_subsidy", "nico_campaign",
                    "hedge_fund"
                ]
            },
            "rig": [{"id": "pennyshaver", "counters": {"credit": 1}}, "cleaver"],
            "servers": [
                {"id": "hq", "ice": [{"id": "palisade", "rezzed": false}]},
                {"id": "rd", "ice": vec![json!({"id":"bran_1_0","rezzed":false});2]},
                {
                    "id": "remote2",
                    "ice": ["bran_1_0"],
                    "root": [{"id": "nico_campaign", "rezzed": false}]
                },
                {
                    "id": "remote3",
                    "root": [{"id": "nico_campaign", "rezzed": true, "counters": {"credit": 3}}]
                }
            ]
        }),
        6,
    );
    p.game.turn = 6;
    let picked = p.pick();
    assert_eq!(picked.kind, "play");
    assert_eq!(picked.id, Some(id("mayfly").unwrap()));
}

#[test]
fn draw_cover_before_installing_a_decoder_to_challenge_game_point() {
    let mut p = hard(
        "boosted",
        json!({
            "clicks": 3,
            "runner": {
                "credits": 6,
                "hand": ["cleaver", "verbal_plasticity", "unity"],
                "deck": vec!["sure_gamble";7],
                "scored": ["superconducting_hub"],
                "discard": [
                    "jailbreak", "vrcation", "mayfly", "leech", "jailbreak", "wildcat_strike",
                    "tread_lightly", "mutual_favor", "telework_contract", "smartware_distributor",
                    "carmen", "conduit", "red_team", "telework_contract", "overclock", "sure_gamble",
                    "creative_commission"
                ]
            },
            "corp": {
                "credits": 3,
                "deck": vec!["hedge_fund";14],
                "hand": vec!["hedge_fund";6],
                "scored": ["orbital_superiority", "send_a_message", "superconducting_hub"],
                "discard": ["hedge_fund", "government_subsidy", "urtica_cipher", "predictive_planogram"]
            },
            "rig": [
                "dzmz_optimizer", "carmen", "cleaver",
                {"id": "pennyshaver", "counters": {"credit": 1}},
                {"id": "conduit", "counters": {"virus": 1}}
            ],
            "servers": [
                {"id": "hq", "ice": vec![json!({"id":"bran_1_0","rezzed":false});2]},
                {"id": "rd", "ice": ["tithe"]},
                {"id": "remote1", "ice": ["bran_1_0", {"id": "palisade", "rezzed": false}]},
                {
                    "id": "remote2",
                    "ice": ["whitespace", "whitespace"],
                    "root": [{"id": "urtica_cipher", "rezzed": false, "counters": {"advancement": 1}}]
                }
            ]
        }),
        7,
    );
    p.game.turn = 11;
    let picked = p.pick();
    assert_eq!(picked.kind, "draw");
}
