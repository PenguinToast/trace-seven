//! tests/matches/rig.test.ts. Pin names independently of the Rust catalog:
//! each observed choice index and every subtype it is compared against have
//! to remain identifiable even if the catalog changes.
use super::*;
use crate::{Action, runner::Choice};

const CENTRALS: [&str; 3] = ["hq", "rd", "archives"];

fn designate(b: &mut Board, site: &str) {
    let name = match site {
        "hq" => "HQ",
        "rd" => "R&D",
        "archives" => "Archives",
        _ => unreachable!(),
    };
    b.choose(|a| a["labelMessage"]["key"] == name);
}

// rig:18
#[test]
fn site_designations_limit_both_the_install_tax_and_the_available_break() {
    for server in CENTRALS {
        let mut p = position(json!([]), &["cyber_cypher", "diwan"], json!([]), &[]);
        p["corp"]["hand"] = json!(["ice_wall"]);
        p["servers"] = json!(CENTRALS.map(|site| json!({"id":site,"ice":["yagura"]})));
        let mut start = Board::open(p);
        for program in ["diwan", "cyber_cypher"] {
            start.card(program);
            designate(&mut start, server);
        }
        for site in CENTRALS {
            let fee = start
                .game
                .install_destinations(&start.game.corp.hand[0])
                .find_map(|(s, fee)| (s == site).then_some(fee));
            assert_eq!(
                fee,
                Some(if site == server { 2 } else { 1 }),
                "{server}: {site}"
            );
            let mut b = start.reopen();
            b.run(site);
            let burst = b
                .offers()
                .iter()
                .position(|a| a["dynamic"] == "auto-pump-and-break");
            assert_eq!(burst.is_some(), site == server, "{server}: {site}");
            if let Some(i) = burst {
                b.choose_index(i, None);
                assert_eq!(b.game.runner.credits, 19);
            }
        }
    }
}

// rig:31
#[test]
fn central_success_only_offers_the_counter_reward_on_the_chosen_server() {
    for server in CENTRALS {
        let mut start = table(json!([]), &["plague"], json!([]), &[]);
        start.card("plague");
        designate(&mut start, server);
        for other in CENTRALS.into_iter().filter(|&s| s != server) {
            let mut miss = start.reopen();
            miss.run(other);
            miss.kind("continue");
            assert!(
                !miss.offers().iter().any(|a| a["answer"] == true),
                "{server}: {other}"
            );
        }
        start.run(server);
        start.kind("continue");
        for accept in [true, false] {
            let mut b = start.reopen();
            b.choose(|a| a["answer"] == accept);
            assert_eq!(
                installed(&b, "plague").unwrap().virus,
                if accept { 2 } else { 0 }
            );
        }
    }
}

// rig:46
#[test]
fn matching_an_installed_declaration_with_a_painted_type_allows_the_paid_break() {
    for name in ["barrier", "code gate", "sentry"] {
        let mut b = table(
            json!(["paintbrush"]),
            &["chameleon"],
            json!(["yagura", "excalibur"]),
            &[],
        );
        b.card("chameleon");
        b.choose(|a| a["mode"] == name);
        b.card("paintbrush");
        b.card("excalibur");
        b.choose(|a| a["labelMessage"]["key"] == name);
        b.run("hq");
        assert!(b.game.ice_has_type(&b.game.servers[0].ice[1], name));
        b.choose(|a| a["id"] == "chameleon" && a["breakCount"].as_u64().is_some_and(|n| n > 0));
        assert_eq!(b.game.runner.credits, 21);
    }
}

// Public secondary subtypes from cardPool2026.json in the order displayed
// by historical/mumbadRunner.ts. The three primary classes are not offered.
const SECONDARY: [&str; 100] = [
    "academic",
    "advertisement",
    "ai",
    "alliance",
    "ambush",
    "ap",
    "beanstalk",
    "bioroid",
    "black ops",
    "caissa",
    "cast",
    "character",
    "chip",
    "clan",
    "clone",
    "cloud",
    "companion",
    "condition",
    "connection",
    "console",
    "consumer grade",
    "corp",
    "corporation",
    "current",
    "cybernetic",
    "cyborg",
    "daemon",
    "decoder",
    "deep net",
    "deflector",
    "destroyer",
    "deva",
    "digital",
    "directive",
    "division",
    "double",
    "enforcer",
    "executive",
    "expansion",
    "expendable",
    "facility",
    "fracter",
    "g mod",
    "gear",
    "genetics",
    "government",
    "grail",
    "gray ops",
    "harmonic",
    "hostile",
    "icebreaker",
    "industrial",
    "initiative",
    "job",
    "killer",
    "liability",
    "link",
    "location",
    "lockdown",
    "mandate",
    "megacorp",
    "mod",
    "morph",
    "mythic",
    "natural",
    "next",
    "observer",
    "off site",
    "orgcrime",
    "political",
    "priority",
    "psi",
    "public",
    "region",
    "remote",
    "reprisal",
    "research",
    "ritzy",
    "run",
    "sabotage",
    "security",
    "security protocol",
    "seedy",
    "sensie",
    "source",
    "stealth",
    "subsidiary",
    "sysop",
    "terminal",
    "tracer",
    "transaction",
    "trap",
    "triple",
    "trojan",
    "unorthodox",
    "unsubstantiated",
    "vehicle",
    "virtual",
    "virus",
    "weapon",
];

// Public choices from gameplayMessages.ts::iceKinds2026 in wire order.
const ICE: [&str; 21] = [
    "barrier",
    "code gate",
    "sentry",
    "bioroid",
    "ap",
    "destroyer",
    "observer",
    "harmonic",
    "mythic",
    "trap",
    "tracer",
    "advertisement",
    "ambush",
    "deep net",
    "deflector",
    "expendable",
    "grail",
    "liability",
    "morph",
    "next",
    "psi",
];

fn grant_subtypes(print: &str, types: &[&str], optional: bool) {
    let mut start = table(json!([]), &[print], json!(["yagura", "ice_wall"]), &[]);
    start.card(print);
    start.run("hq");
    if !optional {
        start.card(print);
    }
    let actions = start.game.actions();
    let offers = start.offers();
    assert_eq!(actions.len(), types.len() + usize::from(optional));
    for (index, action) in actions.iter().enumerate() {
        let expected = index.checked_sub(usize::from(optional)).map(|i| types[i]);
        let picked = match action {
            Action::Answer(false) => None,
            Action::Runner(Choice::Subtype(name)) => Some(name.as_ref()),
            _ => panic!("{print} unexpected choice {action:?}"),
        };
        assert_eq!(picked, expected, "{print} choice {index}");
        let label = &offers[index];
        if !optional {
            assert_eq!(label["message"]["type"], expected.unwrap());
        } else {
            let key = label["labelMessage"]["key"].as_str().unwrap();
            assert_eq!(key.to_lowercase(), expected.unwrap_or("decline"));
        }
        let mut b = start.reopen();
        b.choose_index(index, None);
        let inner = &b.game.servers[0].ice[0];
        let outer = &b.game.servers[0].ice[1];
        for &name in types {
            assert_eq!(
                b.game.ice_has_type(outer, name),
                Some(name) == picked || outer.id.card().has_subtype(name),
                "{print}: choice {index} {picked:?}, checking {name}"
            );
        }
        let program = installed(&b, print).unwrap();
        if let Some(name) = picked {
            assert_eq!(
                b.game.ice_has_type(inner, name),
                inner.id.card().has_subtype(name)
            );
            assert!(b.game.ice_has_type(outer, "barrier"));
            if !optional {
                assert_eq!(program.virus, 1);
            }
        } else {
            assert_eq!(program.used, None);
        }
    }
}

// rig:59
#[test]
fn panchatantra_offers_every_secondary_type_and_can_leave_the_ice_unchanged() {
    grant_subtypes("panchatantra", &SECONDARY, true);
}

#[test]
fn pelangi_grants_exactly_one_ice_subtype_and_spends_one_counter() {
    grant_subtypes("pelangi", &ICE, false);
}

// rig:82
#[test]
fn installed_power_is_permanent_while_an_adjustable_boost_is_reversible() {
    for n in [0, 3] {
        let mut b = table(json!([]), &["atman", "puffer"], json!([]), &[]);
        b.card("atman");
        b.choose(|a| a["mode"] == n);
        b.card("puffer");
        b.card("puffer");
        b.choose(|a| a["mode"] == "add");
        assert_eq!(b.game.runner.credits, 17 - n);
        assert_eq!(strength(&b, "atman"), n);
        assert_eq!(strength(&b, "puffer"), 3);
        b.card("puffer");
        b.choose(|a| a["mode"] == "remove");
        assert_eq!(strength(&b, "puffer"), 2);
    }
}
