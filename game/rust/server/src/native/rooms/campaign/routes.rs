use super::*;
use crate::native::matches::Opening;
use std::collections::BTreeMap;
use trace7_live::manual::{
    self, ManualMatch, Pair,
    Side::{Corp, Runner},
};

fn stock(game: &ManualMatch, registration: &Value, side: manual::Side) {
    let g = game.trusted_game();
    let p = g.player(side);
    let mut counts = BTreeMap::new();
    let installed = if side == Corp {
        g.servers
            .iter()
            .flat_map(|s| s.root.iter().chain(&s.ice))
            .collect::<Vec<_>>()
    } else {
        g.rig.iter().collect()
    };
    for p in p
        .hand
        .iter()
        .chain(&p.deck)
        .chain(&p.discard)
        .chain(installed)
    {
        *counts.entry(p.id.name()).or_insert(0) += 1;
    }
    assert_eq!(json!(counts), registration["cards"]);
}

fn opening(d: SoloDeal, seed: &str) -> ManualMatch {
    let Opening::Registered(pair) = d.opening else {
        panic!("Expected registered story decks")
    };
    if d.options["fullGame"] == true {
        ManualMatch::from_pair(seed, pair)
    } else {
        ManualMatch::mission(seed, pair, d.options["mission"].as_str().unwrap(), None)
    }
    .unwrap()
}

fn check_setup(g: &manual::Game, id: &str) {
    let tool = if g
        .runner
        .hand
        .iter()
        .chain(&g.runner.deck)
        .any(|p| p.id.name() == "conduit")
    {
        "conduit"
    } else {
        "docklands_pass"
    };
    let has = |name: &str| {
        g.corp
            .hand
            .iter()
            .chain(&g.corp.deck)
            .chain(g.servers.iter().flat_map(|s| &s.ice))
            .any(|p| p.id.name() == name)
    };
    type Setup<'a> = (&'a [&'a str], &'a [&'a str], &'a [(&'a str, &'a str)]);
    let (hq, grip, walls): Setup<'_> = match id {
        "receipt" => (
            &[],
            &["sure_gamble", "cleaver", "unity"],
            &[("archives", "palisade")],
        ),
        "terms" => (
            &[],
            &["sure_gamble", "unity", "conduit"],
            &[("rd", "whitespace")],
        ),
        "license" => (
            &["tomorrows_headline"],
            &["sure_gamble", tool, "marjanah"],
            &[("hq", "ping")],
        ),
        "line" => (
            &["offworld_office", "hedge_fund", "whitespace"],
            &[],
            &[("remote1", "palisade")],
        ),
        "vault" => (
            &["hedge_fund", "palisade", "pharos"],
            &["sure_gamble", "docklands_pass", "tailgate"],
            &[("hq", "whitespace")],
        ),
        "clinic" => (
            &["hedge_fund", "karuna", "urtica_cipher"],
            &["sure_gamble", "conduit", "devadatta_drone"],
            &[("rd", "bran_1_0")],
        ),
        "photo" => {
            assert_eq!(
                g.corp
                    .discard
                    .iter()
                    .map(|p| p.id.name())
                    .collect::<Vec<_>>(),
                ["hansei_review", "seamless_launch"]
            );
            (
                &[],
                &["sure_gamble", "marrow", "chastushka"],
                &[("archives", "palisade")],
            )
        }
        "fraud" => (
            &["hedge_fund", "public_trail", "tomorrows_headline"],
            &["sure_gamble", tool, "marjanah"],
            &[("hq", "ping"), ("rd", "ping")],
        ),
        "renew" => (
            &[],
            &["sure_gamble", tool, "mutual_favor"],
            &[
                ("hq", "palisade"),
                ("rd", "whitespace"),
                ("archives", if has("ping") { "ping" } else { "diviner" }),
            ],
        ),
        "seal" => (
            &["hedge_fund", "offworld_office", "seamless_launch"],
            &["sure_gamble", tool],
            if has("bran_1_0") {
                &[
                    ("archives", "palisade"),
                    ("archives", "whitespace"),
                    ("remote1", "whitespace"),
                ]
            } else {
                &[
                    ("archives", "palisade"),
                    ("remote1", "whitespace"),
                    ("remote1", "palisade"),
                ]
            },
        ),
        _ => panic!("Unknown chapter mission {id}"),
    };
    for (hand, expected) in [(&g.corp.hand, hq), (&g.runner.hand, grip)] {
        assert!(
            hand.iter()
                .map(|p| p.id.name())
                .collect::<Vec<_>>()
                .starts_with(expected),
            "{id} {expected:?}"
        );
    }
    let ice = g
        .servers
        .iter()
        .flat_map(|s| s.ice.iter().map(|p| (s.id.as_str(), p.id.name())))
        .collect::<Vec<_>>();
    assert_eq!(ice, walls, "{id}");
}

fn visit(n: u64, flags: Value, routes: &mut usize) {
    let input = json!({"chapter":n,"flags":flags});
    let d = select(&input).unwrap();
    let c = chapter(n, &flags).unwrap();
    assert_eq!(d.deck["side"], c.side.name());
    assert_eq!(d.enemy["side"], c.side.other().name());
    assert_eq!(d.options["storyFlags"], flags);
    assert_eq!(d.options["mission"], c.mission);
    let side = if c.side == Side::Corp { Corp } else { Runner };
    let (home, away) = (d.deck.clone(), d.enemy.clone());
    let game = opening(d, "route");
    stock(&game, &home, side);
    stock(&game, &away, side.other());
    let v = manual::board(&game, side);
    assert_eq!(v["corp"]["goal"], 7);
    assert_eq!(v["runner"]["goal"], 7);
    if n == 8 || n == 9 {
        assert_eq!(side, if n == 8 { Runner } else { Corp });
        assert!(v.get("mission").is_none());
        let ordinary = Pair::new(
            deck::preset(c.deck, c.side).unwrap().registration,
            deck::preset(c.enemy, c.side.other()).unwrap().registration,
        )
        .unwrap();
        let ordinary = ManualMatch::from_pair("route", ordinary).unwrap();
        assert_eq!(v, manual::board(&ordinary, side));
    } else {
        assert_eq!(v["mission"]["id"], c.mission);
        check_setup(game.trusted_game(), c.mission);
    }
    let choice = match n {
        1 => Some(("contact", ["beto", "iara"])),
        2 => Some(("route", ["docklands", "conduit"])),
        4 => Some(("custody", ["vault", "decoy"])),
        7 => Some(("body", ["clinic", "studio"])),
        9 => Some(("tape", ["erase", "commission"])),
        _ => None,
    };
    if let Some((name, options)) = choice {
        assert!(flags.get(name).is_none());
        for value in options {
            let mut next = flags.clone();
            next[name] = value.into();
            for i in 1..=n {
                assert_eq!(prior(i, &next), prior(i, &flags));
                assert_eq!(chapter(i, &next).unwrap(), chapter(i, &flags).unwrap());
            }
            match value {
                "docklands" | "conduit" => assert_eq!(chapter(n + 1, &next).unwrap().deck, value),
                "vault" => assert_eq!(chapter(n + 1, &next).unwrap().deck, "built"),
                "decoy" => assert_eq!(chapter(n + 1, &next).unwrap().deck, "mirror"),
                _ => (),
            }
            visit(n + 1, next, routes);
        }
    } else if n < 10 {
        visit(n + 1, flags, routes)
    } else {
        *routes += 1;
    }
}

#[test]
fn all_routes_have_legal_complete_deals_and_cannot_change_their_own_journal() {
    let mut routes = 0;
    visit(1, json!({}), &mut routes);
    assert_eq!(routes, 32);
    let branch = |v| chapter(8, &json!({"body":v})).unwrap();
    assert_ne!(branch("clinic").enemy, branch("studio").enemy);
    assert_eq!(
        chapter(10, &json!({"tape":"commission"})).unwrap().side,
        Side::Corp
    );
    assert_eq!(
        chapter(10, &json!({"tape":"erase"})).unwrap().side,
        Side::Runner
    );
}

#[test]
fn an_injury_changes_neither_the_chapter_deal_nor_its_branch_options() {
    for n in [5, 7, 9] {
        for route in ["vault", "decoy"] {
            let deal = |reason| {
                select(&json!({"chapter":n,"flags":{"custody":route},"reason":reason})).unwrap()
            };
            let regular = deal("Mission complete");
            let injury = deal("Flatline");
            assert_eq!(regular.side, injury.side);
            assert_eq!(regular.deck, injury.deck);
            assert_eq!(regular.enemy, injury.enemy);
            assert_eq!(regular.options, injury.options);
            assert_eq!(regular.title, injury.title);
        }
    }
}
