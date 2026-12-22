//! Acting-seat boundary for the compact policy wire, including the action menu.
use std::collections::BTreeMap;
use trace7_sim::{
    catalog::{Deck, Registration, Side, id},
    deal::CardId,
    game::{Game, Phase},
    tensor::{Encoder, registrations},
};

fn lists() -> [Deck; 2] {
    let all: BTreeMap<String, Registration> =
        serde_json::from_str(include_str!("../../../data/decks.json")).unwrap();
    [
        all["boosted-corp"].expand(Side::Corp).unwrap(),
        all["boosted-runner"].expand(Side::Runner).unwrap(),
    ]
}

fn simple_workload(forced_passes: bool) -> Workload {
    Workload {
        forced_passes,
        live_ice: false,
        subroutines: false,
        captions: false,
        run_history: false,
        corp_text: false,
        access_links: false,
        current_links: false,
        structured_runs: false,
        linked_choices: false,
        games: 1,
        parallel: 1,
        seed: "pass".into(),
        replay_seeds: None,
    }
}

#[cfg(feature = "fork-policy")]
#[test]
fn wrong_fork_origin_produces_no_inference_rows() {
    let spec = simple_workload(true);
    let mut wire = Vec::new();
    let prefixes = br#"[{"deal":0,"choices":[0],"opening":"wrong"}]"#;
    let err = policy::fork::stream(
        &spec,
        &[lists()],
        &prefixes[..],
        std::io::empty(),
        &mut wire,
    )
    .unwrap_err();
    assert_eq!(err, "Wrong Runner fork origin on deal 0");
    assert!(wire.is_empty());
}

#[test]
fn forced_passes_preserve_every_choice_and_terminal() {
    let play = |forced_passes| {
        let spec = simple_workload(forced_passes);
        let mut wire = Vec::new();
        let actions = [0u8; 4 * 6000];
        policy::stream(&spec, &[lists()], false, &actions[..], &mut wire).unwrap();
        let mut frames = wire.as_slice();
        let mut menus = Vec::new();
        let mut passes = 0;
        let number = |b: &[u8]| u32::from_le_bytes(b[..4].try_into().unwrap()) as usize;
        loop {
            assert_eq!(number(frames), 0x37545003 + forced_passes as usize);
            if number(&frames[12..]) == 1 {
                assert_eq!(number(&frames[8..]), 0);
                if forced_passes {
                    passes = number(&frames[28..]);
                }
                let steps = number(&frames[24..]);
                assert_eq!(steps, passes + menus.len());
                assert!(passes > 0);
                return (menus, passes, number(&frames[20..]), steps);
            }
            assert_eq!(number(&frames[8..]), 1);
            let data = &frames[24..];
            let word = |i: usize| i16::from_le_bytes(data[i * 2..i * 2 + 2].try_into().unwrap());
            let start = 52 + word(0) as usize * 32;
            let n = word(1) as usize;
            if n == 1 && word(start + 1) == 12 {
                assert!(!forced_passes);
                passes += 1;
            } else {
                // Previous action is deliberately different. Compare the
                // complete menu, including every source and target pointer.
                menus.push((word(4), data[2 * start..2 * (start + 36 * n)].to_vec()));
            }
            frames = &frames[16 + number(&frames[4..])..];
        }
    };
    assert_eq!(play(false), play(true));
}

fn action(lists: &[Deck; 2], seat: Side) -> Game {
    let mut g = Game::new("tensor", &lists[0], &lists[1]).unwrap();
    // Keep, pass, click for credits and discard the first card if over limit.
    let mut menu = Vec::new();
    for _ in 0..50 {
        if g.phase == Phase::Action && g.side == seat {
            return g;
        }
        g.actions(&mut menu);
        g.apply(menu[0]).unwrap();
    }
    panic!("Did not reach {seat:?} action");
}

fn words(g: &Game, lists: &[Deck; 2]) -> Vec<i16> {
    let mut menu = Vec::new();
    g.actions(&mut menu);
    let mut dst = Vec::new();
    Encoder::default().encode(g, &registrations(lists), &menu, None, &mut dst);
    dst
}

fn board(words: &[i16]) -> impl Iterator<Item = &[i16]> {
    words[4 + 48..].chunks_exact(32).take(words[0] as usize)
}

fn swap_hidden(card: &mut CardId, deck: &mut [CardId]) {
    let different = deck.iter_mut().find(|c| **c != *card).unwrap();
    std::mem::swap(card, different);
}

#[test]
fn both_seats_get_both_registrations_as_counts_but_neither_shuffle_nor_opposing_hand() {
    let lists = lists();
    for seat in [Side::Corp, Side::Runner] {
        let mut g = action(&lists, seat);
        let before = words(&g, &lists);
        g.deal.corp.deck.reverse();
        g.deal.runner.deck.reverse();
        let other = if seat.is_corp() {
            &mut g.deal.runner
        } else {
            &mut g.deal.corp
        };
        swap_hidden(&mut other.hand[0], &mut other.deck);
        assert_eq!(before, words(&g, &lists));

        for i in 0..2 {
            let mut variant = lists.clone();
            variant[i].copies.reverse();
            assert_eq!(before, words(&g, &variant));
            let zone = i as i16 + 1;
            let printed = variant[i].copies[0];
            let count = |data: &[i16]| {
                board(data)
                    .find(|r| r[1] == zone && r[0] == printed as i16)
                    .map_or(0, |r| r[4])
            };
            let copies = &mut variant[i].copies;
            let expected = copies.iter().filter(|&&c| c == printed).count() as i16;
            assert_eq!(count(&before), expected);
            copies[0] = *copies.last().unwrap();
            assert_eq!(count(&words(&g, &variant)), expected - 1);
        }

        let actor = if seat.is_corp() {
            &mut g.deal.corp
        } else {
            &mut g.deal.runner
        };
        swap_hidden(&mut actor.hand[0], &mut actor.deck);
        assert_ne!(before, words(&g, &lists));
    }
}

#[test]
fn unseen_root_ice_and_archives_hide_printed_properties_until_visible() {
    let lists = lists();
    let mut g = action(&lists, Side::Corp);
    // Arrange the two copies in HQ, then let the engine construct their
    // installation state and open the following Runner action window.
    let mut menu = vec![];
    for (name, server) in [("palisade", "new"), ("offworld_office", "remote1")] {
        let deck = &mut g.deal.corp.deck;
        let print = id(name).unwrap();
        let index = deck.iter().position(|&c| c == print).unwrap();
        let slot = g.deal.corp.hand.len();
        g.deal.corp.hand.push(deck.remove(index));
        g.actions(&mut menu);
        let play = menu
            .iter()
            .find(|a| a.kind == "play" && a.hand == Some(slot) && a.server == Some(server))
            .unwrap();
        g.apply(*play).unwrap();
        for _ in 0..2 {
            g.actions(&mut menu);
            g.apply(*menu.iter().find(|a| a.kind == "continue").unwrap())
                .unwrap();
        }
    }
    for _ in 0..30 {
        if g.phase == Phase::Action && g.side == Side::Runner {
            break;
        }
        g.actions(&mut menu);
        g.apply(menu[0]).unwrap();
    }
    assert_eq!((g.phase, g.side), (Phase::Action, Side::Runner));
    assert_eq!(g.visible_discard(Side::Corp).collect::<Vec<_>>(), [None]);
    let before = words(&g, &lists);
    let other = &mut g.servers.sites[3];
    for (print, name) in [
        (&mut other.ice[0].id, "karuna"),
        (&mut other.root[0].id, "urtica_cipher"),
    ] {
        let index = g
            .deal
            .corp
            .deck
            .iter()
            .position(|&c| c == id(name).unwrap())
            .unwrap();
        std::mem::swap(print, &mut g.deal.corp.deck[index]);
    }
    swap_hidden(&mut g.discard[0][0], &mut g.deal.corp.deck);
    assert_eq!(before, words(&g, &lists));
    let root = ("remote1", false, 0);
    g.servers.get_mut(root).unwrap().advancement = 1;
    let advanced = words(&g, &lists);
    assert_ne!(before, advanced);
    assert!(board(&advanced).any(|r| r[1] == 16 && r[0] == 0 && r[7] == 1));
    g.servers.get_mut(root).unwrap().seen = true;
    let known = words(&g, &lists);
    assert!(board(&known).any(|r| r[1] == 16 && r[0] == id("urtica_cipher").unwrap() as i16));
}

#[test]
fn central_access_shows_the_selected_card_but_not_the_rest_of_hq_or_rd() {
    let lists = lists();
    for server in ["hq", "rd"] {
        let mut g = action(&lists, Side::Runner);
        let mut menu = Vec::new();
        g.actions(&mut menu);
        let run = menu
            .iter()
            .find(|a| a.kind == "run" && a.server == Some(server))
            .unwrap();
        g.apply(*run).unwrap();
        for _ in 0..12 {
            if g.phase == Phase::Access {
                break;
            }
            assert!(board(&words(&g, &lists)).all(|r| r[1] != 18));
            g.actions(&mut menu);
            g.apply(*menu.iter().find(|a| a.kind == "continue").unwrap())
                .unwrap();
        }
        assert_eq!((g.phase, g.side), (Phase::Access, Side::Runner));
        let access = g.run.as_ref().unwrap();
        let before = words(&g, &lists);
        let shown: Vec<_> = board(&before)
            .filter(|r| r[1] == 18)
            .map(|r| r[0])
            .collect();
        assert_eq!(shown, [access.focused(&g).unwrap() as i16]);
        let visible = board(&before).filter(|r| r[1] == 5 && r[0] != 0).count();
        assert_eq!(visible, usize::from(server == "hq"));

        let other = usize::from(server == "hq" && access.slot == Some(0));
        let corp = &mut g.deal.corp;
        swap_hidden(&mut corp.hand[other], &mut corp.deck[1..]);
        corp.deck[1..].reverse();
        assert_eq!(before, words(&g, &lists));
    }
}

#[test]
fn stack_search_shows_choices_without_exposing_their_private_stack_slots() {
    let lists = lists();
    let mut g = action(&lists, Side::Runner);
    let p = &mut g.deal.runner;
    let event = id("mutual_favor").unwrap();
    if !p.hand.contains(&event) {
        let i = p.deck.iter().position(|&c| c == event).unwrap();
        std::mem::swap(&mut p.hand[0], &mut p.deck[i]);
    }
    let mut menu = Vec::new();
    g.actions(&mut menu);
    g.apply(*menu.iter().find(|a| a.id == Some(event)).unwrap())
        .unwrap();
    assert_eq!(g.phase, Phase::Effect);
    g.actions(&mut menu);
    assert!(menu.iter().filter_map(|a| a.id).count() > 1);
    let before = words(&g, &lists);
    g.deal.runner.deck.reverse();
    let mut permuted = Vec::new();
    g.actions(&mut permuted);
    assert_ne!(menu, permuted, "physical search slots must have changed");
    assert_eq!(before, words(&g, &lists));
}

// Exercise the binary's stream over in-memory pipes. These are the only
// workload fields it reads once the registered pairs have been validated.
struct Workload {
    forced_passes: bool,
    live_ice: bool,
    subroutines: bool,
    captions: bool,
    run_history: bool,
    corp_text: bool,
    access_links: bool,
    current_links: bool,
    structured_runs: bool,
    linked_choices: bool,
    games: usize,
    parallel: usize,
    seed: String,
    replay_seeds: Option<Vec<String>>,
}

#[path = "../src/policy.rs"]
mod policy;

#[test]
fn policy_run_history_keeps_two_simultaneous_servers_in_separate_deals() {
    let pair = lists();
    for (bypass, version) in [
        (false, 6),
        (true, 6),
        (false, 8),
        (true, 8),
        (false, 9),
        (true, 9),
        (true, 10),
        (true, 11),
    ] {
        let access_links = version >= 8;
        let current_links = version >= 9;
        let spec = Workload {
            forced_passes: bypass,
            live_ice: true,
            subroutines: true,
            captions: true,
            run_history: true,
            corp_text: false,
            access_links,
            current_links,
            structured_runs: version == 10,
            linked_choices: version == 11,
            games: 2,
            parallel: 2,
            seed: "parallel".into(),
            replay_seeds: None,
        };
        let starters = ["hq", "rd"].map(|server| {
            let deal = usize::from(server == "rd");
            let mut g = Game::new(&format!("parallel/{deal}"), &pair[0], &pair[1]).unwrap();
            let mut picks = Vec::new();
            let mut menu = Vec::new();
            loop {
                g.actions(&mut menu);
                if g.phase == Phase::Action && g.side == Side::Runner {
                    let i = menu
                        .iter()
                        .position(|a| a.kind == "run" && a.server == Some(server))
                        .unwrap();
                    picks.push(i as u32);
                    break;
                }
                if !bypass || menu.len() != 1 || menu[0].kind != "continue" {
                    picks.push(0);
                }
                g.apply(menu[0]).unwrap();
            }
            picks
        });
        assert_eq!(starters[0].len(), starters[1].len());
        let prefix: Vec<u8> = (0..starters[0].len())
            .flat_map(|i| starters.iter().flat_map(move |p| p[i].to_le_bytes()))
            .collect();
        let mut wire = Vec::new();
        policy::stream(
            &spec,
            std::slice::from_ref(&pair),
            false,
            std::io::Read::chain(&prefix[..], std::io::repeat(0)),
            &mut wire,
        )
        .unwrap();
        let number = |b: &[u8]| u32::from_le_bytes(b[..4].try_into().unwrap()) as usize;
        let mut frames = wire.as_slice();
        let mut seen = [false; 2];
        while !seen.iter().all(|x| *x) {
            let magic = 0x37545003 + 4 * (version - 2);
            assert_eq!(number(frames), magic + usize::from(bypass));
            assert_eq!(number(&frames[12..]), 0);
            let mut rows = &frames[16..];
            for _ in 0..number(&frames[8..]) {
                let deal = number(rows);
                let len = number(&rows[4..]) * 2;
                let (bytes, rest) = rows[8..].split_at(len);
                rows = rest;
                let data: Vec<_> = bytes
                    .chunks_exact(2)
                    .map(|v| i16::from_le_bytes([v[0], v[1]]))
                    .collect();
                if data[4] == 1 && data[4 + 25] != 0 {
                    let counts: Vec<_> = board(&data)
                        .filter(|row| row[1] == 14)
                        .map(|row| row[16])
                        .collect();
                    assert_eq!(counts, if deal == 0 { [1, 0, 0] } else { [0, 1, 0] });
                    if data[4 + 3] == 4 {
                        // Runner access
                        if spec.structured_runs {
                            let success: Vec<_> = board(&data)
                                .filter(|row| row[1] == 14)
                                .map(|row| row[17])
                                .collect();
                            assert_eq!(success, counts);
                        }
                        let action = 52 + 32 * data[0] as usize;
                        let source = data[action + 2] as usize;
                        let face = board(&data).nth(source - 1).unwrap();
                        // This HQ card is projected. The R&D card still has
                        // only a synthetic face, even in the new profile.
                        assert_eq!(face[1], if access_links && deal == 0 { 5 } else { 18 });
                        assert_eq!(face[0], data[action]);
                        if current_links {
                            assert_eq!(face[15], 1);
                            assert_eq!(board(&data).filter(|b| b[1] == 18).count(), deal);
                        }
                        seen[deal] = true;
                    }
                }
            }
            frames = &frames[16 + number(&frames[4..])..];
        }
    }
}

#[test]
fn policy_memory_is_private_to_each_seat_and_resets_when_a_slot_is_reused() {
    let spec = Workload {
        forced_passes: false,
        live_ice: false,
        subroutines: false,
        captions: false,
        run_history: false,
        corp_text: false,
        access_links: false,
        current_links: false,
        structured_runs: false,
        linked_choices: false,
        games: 3,
        parallel: 2,
        seed: "history".into(),
        replay_seeds: None,
    };
    // On deal 0 the Runner redraws. On deal 1 the Corp redraws. After that
    // action zero always keeps, continues, clicks for credits or discards.
    let mut picks = vec![0u8; 4 * 6000 * spec.games];
    picks[4] = 1;
    picks[8] = 1;
    let mut wire = Vec::new();
    policy::stream(&spec, &[lists()], false, &picks[..], &mut wire).unwrap();

    let mut frames = wire.as_slice();
    let mut steps = [0; 3];
    let number = |b: &[u8]| u32::from_le_bytes(b[..4].try_into().unwrap()) as usize;
    while !frames.is_empty() {
        let n = number(&frames[8..]);
        let done = number(&frames[12..]);
        let mut rows = &frames[16 + done * 12..];
        for _ in 0..n {
            let deal = number(rows);
            let len = number(&rows[4..]) * 2;
            let (bytes, rest) = rows[8..].split_at(len);
            rows = rest;
            let step = steps[deal];
            steps[deal] += 1;
            if step >= 4 {
                continue;
            }
            let data: Vec<_> = bytes
                .chunks_exact(2)
                .map(|v| i16::from_le_bytes([v[0], v[1]]))
                .collect();
            let seat = step % 2;
            assert_eq!(data[4], seat as i16);
            let previous: Vec<_> = board(&data).filter(|r| r[1] == 22).map(|r| r[3]).collect();
            if step < 2 {
                assert!(previous.is_empty());
            } else {
                let redraw = (deal, seat) == (0, 1) || (deal, seat) == (1, 0);
                assert_eq!(previous, [if redraw { 19 } else { 18 }]);
            }
        }
        frames = &frames[16 + number(&frames[4..])..];
    }
    assert!(steps.iter().all(|&n| n >= 4));
}
