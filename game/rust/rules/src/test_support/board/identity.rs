//! Identity decisions from tests/matches/identityAccessAndScoring.test.ts.
//! Play both sides of an ordinary starter match. Board::choose_index also
//! reopens and replays each choice, checking the private state and both views.
use super::{Board, view};
use crate::{
    Action, Phase, Piece,
    Side::{self, Corp, Runner},
    Uid, id,
};
use serde_json::Value;

fn table() -> Board {
    Board::start(crate::test_support::rig::starter(), "rules".into())
}

// Register identities with setup choices or click-action history before the
// deal so the engine initializes the same observers as an ordinary match.
pub(super) fn deal(seed: &str, print: &str, format: &str) -> Board {
    let mut decks = crate::test_support::rig::starter_decks();
    let identity = id(print).unwrap();
    let seat = if identity.card().side == Corp { 0 } else { 1 };
    decks[seat].identity = identity;
    decks[seat].format = format.into();
    Board::start(crate::Game::new(seed, decks).unwrap(), seed.into())
}

// Same pre-mulligan setup as tests/rulings/legacyBoardHelpers.ts.
pub(super) fn opening() -> Board {
    let mut b = table();
    b.game.serial = 7;
    b.game.goal = 7;
    b.game.runner.credits = 30;
    b.game.corp.credits = 30;
    b.game.runner.hand.clear();
    b.game.corp.hand.clear();
    b.game.corp.deck.clear();
    for _ in 0..10 {
        top(&mut b, "hedge_fund");
    }
    identity(&mut b, "iain_stirling_retired_spook");
    b
}

pub(super) fn copy(b: &mut Board, print: &str) -> Piece {
    b.game.create_copy(id(print).unwrap()).unwrap()
}
pub(super) fn identity(b: &mut Board, print: &str) -> Uid {
    let mut card = copy(b, print);
    let uid = card.uid;
    card.faceup = true;
    let owner = card.id.card().side;
    b.game.player_mut(owner).identity = card;
    uid
}
pub(super) fn hand(b: &mut Board, print: &str) -> Uid {
    let p = copy(b, print);
    let uid = p.uid;
    b.game.player_mut(p.id.card().side).hand.insert(0, p);
    uid
}
pub(super) fn top(b: &mut Board, print: &str) -> Uid {
    let p = copy(b, print);
    let uid = p.uid;
    b.game.player_mut(p.id.card().side).deck.insert(0, p);
    uid
}
pub(super) fn discard(b: &mut Board, print: &str) -> Uid {
    let mut p = copy(b, print);
    let uid = p.uid;
    p.faceup = true;
    b.game.player_mut(p.id.card().side).discard.insert(0, p);
    uid
}
pub(super) fn install(b: &mut Board, print: &str, site: &str) -> Uid {
    if id(print).unwrap().card().side == Runner {
        // These are already installed in the authored opening position.
        let mut card = copy(b, print);
        let uid = card.uid;
        card.faceup = true;
        b.game.rig.push(card);
        return uid;
    }
    let uid = hand(b, print);
    b.game.install_corp(uid, site.into(), 0).unwrap();
    b.game.settle().unwrap();
    assert!(b.game.installed().any(|p| p.uid == uid));
    uid
}
pub(super) fn agenda(b: &mut Board, print: &str, site: &str) -> Uid {
    let uid = install(b, print, site);
    b.game.piece_mut(uid).unwrap().advancement = id(print).unwrap().card().advancement.unwrap();
    uid
}
fn has(cards: &[Piece], uid: Uid) -> bool {
    cards.iter().any(|p| p.uid == uid)
}
fn site(b: &Board, uid: Uid) -> &str {
    &b.game
        .servers
        .iter()
        .find(|s| has(&s.root, uid) || has(&s.ice, uid))
        .expect("missing installed card")
        .id
}
fn frame(b: &Board, side: Side) -> Value {
    view::view(&b.game, side, &b.game.actions())
}

#[track_caller]
pub(super) fn exact(b: &mut Board, desired: Action) {
    let menu = b.game.actions();
    let i = menu
        .iter()
        .position(|a| *a == desired)
        .unwrap_or_else(|| panic!("missing {desired:?} in {menu:?}"));
    b.choose_index(i, None);
}
#[track_caller]
pub(super) fn boolean(b: &mut Board, yes: bool) {
    let desired = Action::Answer(yes);
    if b.game.actions().contains(&desired) {
        exact(b, desired)
    } else {
        b.choose(|r| r["answer"] == yes)
    }
}
#[track_caller]
pub(super) fn choose(b: &mut Board, uid: Uid) {
    b.choose_copy(uid, |r| r["kind"] != "rez");
}
#[track_caller]
pub(super) fn decline(b: &mut Board) {
    if b.game.actions().contains(&Action::Answer(false)) {
        boolean(b, false)
    } else {
        b.choose(|r| r["mode"] == "decline" || r["defaultDecline"] == true || r["answer"] == false)
    }
}
#[track_caller]
pub(super) fn amount(b: &mut Board, n: i16) {
    b.choose(|r| r["mode"] == n || r["bid"] == n || r["amountOffer"]["value"] == n)
}
#[track_caller]
pub(super) fn start(b: &mut Board, side: Side) {
    b.kind("keep");
    if side == Corp {
        b.kind("keep");
    } else {
        // The starter has no opening setup effect. The TS fixtures start a
        // Runner turn directly, so there is no Corp draw before these runs.
        b.game.begin_turn(Runner).unwrap();
        b.game.settle().unwrap();
        b.present();
    }
    b.until_action();
    assert_eq!(b.game.active, side);
}
#[track_caller]
pub(super) fn through(b: &mut Board, stop: impl Fn(&Board) -> bool) {
    for _ in 0..25 {
        if stop(b) {
            return;
        }
        let menu = b.game.actions();
        let idx = menu
            .iter()
            .position(|a| {
                matches!(
                    a,
                    Action::Continue
                        | Action::Discard(_)
                        | Action::Credit
                        | Action::EndTurn
                        | Action::Keep
                )
            })
            .or_else(|| (menu.len() == 1 && b.game.run.is_some()).then_some(0))
            .unwrap_or_else(|| panic!("unexpected pending choice: {menu:?}"));
        b.choose_index(idx, None);
    }
    panic!("did not reach requested step")
}
pub(super) fn turn(b: &mut Board, side: Side) {
    through(b, |t| {
        t.game.active == side && t.game.phase == Phase::Action
    });
}
fn run(b: &mut Board, site: &str) {
    start(b, Runner);
    b.run(site);
}
fn pending(b: &Board) -> bool {
    b.game.phase == Phase::Choice || b.game.phase == Phase::Runner
}
fn score(b: &mut Board, target: Uid) {
    exact(b, Action::Score(target));
    let handle = b.game.uid(target);
    if b.offers()
        .iter()
        .any(|r| r["card"] == handle && r["kind"] != "ability")
    {
        choose(b, target);
    }
}

#[test]
fn scoring_hostile_takeover_offers_each_identity_its_own_reward() {
    for print in [
        "haas_bioroid_precision_design",
        "titan_transnational_investing_in_your_future",
        "sportsmetal_go_big_or_go_home",
        "new_angeles_sol_your_news",
        "editorial_division_ad_nihilum",
    ] {
        for option in 0..=if print.starts_with("editorial") { 2 } else { 1 } {
            let mut b = table();
            identity(&mut b, print);
            let target = agenda(&mut b, "hostile_takeover", "new");
            let current = discard(&mut b, "lag_time");
            let black = top(&mut b, "scorched_earth");
            top(&mut b, "hedge_fund");
            start(&mut b, Corp);
            let initial = b.game.corp.hand.len();
            score(&mut b, target);
            let take = option > 0;
            if print.starts_with("editorial") {
                boolean(&mut b, take);
                if take {
                    assert!(b.offers().iter().any(|r| r["card"] == b.game.uid(black)));
                    if option == 2 {
                        choose(&mut b, black)
                    } else {
                        decline(&mut b)
                    }
                }
                b.until_action();
                assert_eq!(b.game.corp.hand.len(), initial + usize::from(option == 2));
                assert_eq!(has(&b.game.corp.hand, black), option == 2);
                assert_eq!(has(&b.game.corp.deck, black), option != 2);
            } else if print.starts_with("sportsmetal") {
                boolean(&mut b, take);
                assert_eq!(b.game.corp.credits, if take { 14 } else { 12 });
                assert_eq!(b.game.corp.hand.len(), initial + if take { 0 } else { 2 });
            } else if print.starts_with("titan") {
                boolean(&mut b, take);
                assert_eq!(b.game.piece(target).unwrap().agenda, i16::from(take));
            } else {
                if take {
                    choose(&mut b, current)
                } else {
                    decline(&mut b)
                }
                assert_eq!(has(&b.game.corp.discard, current), !take);
                if take && print.starts_with("haas") {
                    assert!(has(&b.game.corp.hand, current))
                } else if take {
                    assert_eq!(b.game.current(Corp).unwrap().uid, current);
                }
            }
            assert_eq!(b.game.bad_pub, 1);
        }
    }
}

#[test]
fn central_run_rewards_keep_the_correct_seat_and_the_selected_copies() {
    for print in [
        "alice_merchant_clan_agitator",
        "laramy_fisk_savvy_investor",
        "dewi_subrotoputri_pedagogical_dhalang",
        "mercury_chrome_libertador",
        "zahya_sadeghi_versatile_smuggler",
        "pravdivost_consulting_political_solutions",
        "silhouette_stealth_operative",
        "steve_cambridge_master_grifter",
    ] {
        for take in [true, false] {
            let mut b = table();
            let me = identity(&mut b, print);
            let server = if print.starts_with("alice") {
                "archives"
            } else if print.starts_with("silhouette") || print.starts_with("steve") {
                "hq"
            } else {
                "rd"
            };
            if print.starts_with("dewi") {
                for _ in 0..4 {
                    install(&mut b, "cleaver", "");
                }
            }
            let wall = install(&mut b, "ice_wall", "new");
            let heap = discard(&mut b, "akamatsu_mem_chip");
            let other = discard(&mut b, "sure_gamble");
            let second = top(&mut b, "hedge_fund");
            top(&mut b, "hedge_fund");
            run(&mut b, server);
            // A voluntary extra access is offered during the breach window.
            through(&mut b, |t| {
                pending(t) || t.game.actions().contains(&Action::Answer(true))
            });
            let hq = b.game.corp.hand.len();
            let credits = b.game.runner.credits;
            if print.starts_with("alice") {
                let card = b.game.corp.hand[usize::from(take)].uid;
                choose(&mut b, card);
                assert!(has(&b.game.corp.discard, card));
            } else if print.starts_with("pravdivost") {
                if take {
                    choose(&mut b, wall)
                } else {
                    decline(&mut b)
                }
                assert_eq!(b.game.piece(wall).unwrap().advancement, i16::from(take));
            } else if print.starts_with("steve") {
                if take {
                    choose(&mut b, heap);
                    assert!(b.offers().iter().any(|r| r["card"] == b.game.uid(other)));
                    choose(&mut b, other);
                    assert_eq!(b.game.side, Corp);
                    choose(&mut b, other);
                } else {
                    decline(&mut b)
                }
                assert_eq!(b.accesses.len(), 1);
                assert_eq!(has(&b.game.runner.hand, heap), take);
                assert_eq!(has(&b.game.runner.discard, heap), !take);
                assert_eq!(has(&b.game.runner.removed, other), take);
            } else if print.starts_with("silhouette") {
                if take {
                    choose(&mut b, wall)
                } else {
                    decline(&mut b)
                }
                assert_eq!(b.game.piece(wall).unwrap().runner_seen, take);
                let wall = id("ice_wall").unwrap();
                assert_eq!(
                    b.game.activity().events.iter().any(|entry| matches!(
                        &entry.fact, crate::Occurrence::Reveal {
                            side: Runner, ids, from: Some(crate::Location::Installed(_)), ..
                        } if ids.contains(&wall)
                    )),
                    take
                );
            } else {
                boolean(&mut b, take);
                if print.starts_with("laramy") {
                    assert_eq!(b.game.corp.hand.len(), hq + usize::from(take));
                }
                if print.starts_with("dewi") || print.starts_with("zahya") {
                    assert_eq!(b.game.runner.credits, credits + i16::from(take));
                }
                if print.starts_with("mercury") {
                    through(&mut b, |t| t.game.run.is_none());
                    assert_eq!(b.accesses.len(), 1 + usize::from(take));
                    assert!(has(&b.game.corp.deck, second));
                }
                if print.starts_with("dewi") {
                    assert_eq!(b.game.piece(me).unwrap().face != 0, take);
                }
            }
        }
    }
}

#[test]
fn an_rd_steal_runs_the_correct_identity_response_after_scoring() {
    for print in [
        "argus_security_protection_guaranteed",
        "thule_subsea_safety_below",
        "poetri_luxury_brands_all_the_rage",
        "leela_patel_trained_pragmatist",
        "tao_salonga_telepresence_magician",
    ] {
        for take in [true, false] {
            let mut b = table();
            let first = install(&mut b, "ice_wall", "hq");
            let second = install(&mut b, "ice_wall", "archives");
            identity(&mut b, print);
            if print.starts_with("tao") {
                install(&mut b, "ice_wall", "new");
            }
            let extra = hand(&mut b, "ice_wall");
            let steal = top(&mut b, "offworld_office");
            run(&mut b, "rd");
            through(&mut b, pending);
            let grip = b.game.runner.hand.len();
            let clicks = b.game.runner.clicks;
            let credits = b.game.runner.credits;
            assert!(has(&b.game.runner.scored, steal));
            if print.starts_with("argus") {
                boolean(&mut b, take);
                assert_eq!(b.game.runner.tags, u16::from(take));
                assert_eq!(b.game.runner.hand.len(), grip - if take { 0 } else { 2 });
            } else if print.starts_with("thule") {
                boolean(&mut b, take);
                assert_eq!(b.game.runner.core, u8::from(!take));
                assert_eq!(b.game.runner.clicks, clicks - u8::from(take));
                assert_eq!(b.game.runner.credits, credits - 2 * i16::from(take));
            } else if print.starts_with("leela") {
                choose(&mut b, if take { first } else { second });
                for (uid, returned) in [(first, take), (second, !take)] {
                    assert_eq!(has(&b.game.corp.hand, uid), returned);
                    assert_eq!(b.game.installed().any(|p| p.uid == uid), !returned);
                }
            } else if print.starts_with("tao") {
                if take {
                    choose(&mut b, first);
                    choose(&mut b, second)
                } else {
                    decline(&mut b)
                }
                assert!(b.game.run.is_none());
                assert_eq!(site(&b, first), if take { "archives" } else { "hq" });
                assert_eq!(site(&b, second), if take { "hq" } else { "archives" });
            } else {
                if take {
                    choose(&mut b, extra);
                    b.choose(|r| r["server"] == "rd" || r["mode"] == "rd")
                } else {
                    decline(&mut b)
                }
                assert!(b.game.run.is_none());
                assert_eq!(has(&b.game.corp.hand, extra), !take);
                if take {
                    assert_eq!(site(&b, extra), "rd");
                }
            }
        }
    }
}

#[test]
fn the_first_five_horde_rewards_follow_power_without_a_mode_decision() {
    use trace7_cards::modes::Key::{CorpLoss, Draw, Gain, GainClick, TrashNextAccess};
    for (power, mode) in [Gain, Draw, GainClick, CorpLoss, TrashNextAccess]
        .into_iter()
        .enumerate()
    {
        let mut b = table();
        identity(&mut b, "reboot_the_horde_defiant_disenfrancistos");
        b.game.runner.identity.power = power as i16;
        let card = top(&mut b, "hedge_fund");
        start(&mut b, Runner);
        let grip = b.game.runner.hand.len();
        let clicks = b.game.runner.clicks;
        let runner = b.game.runner.credits;
        let corp = b.game.corp.credits;
        b.run("rd");
        through(&mut b, |t| t.game.run.is_none());
        assert_eq!(b.game.runner.identity.power, power as i16 + 1);
        assert_eq!(b.game.runner.credits, runner + 2 * i16::from(mode == Gain));
        assert_eq!(
            b.game.runner.hand.len(),
            grip + usize::from(mode == Draw) - usize::from(mode == GainClick)
        );
        assert_eq!(
            b.game.runner.clicks,
            clicks - 1 + u8::from(mode == GainClick)
        );
        assert_eq!(b.game.corp.credits, corp - i16::from(mode == CorpLoss));
        assert_eq!(has(&b.game.corp.discard, card), mode == TrashNextAccess);
        assert_eq!(has(&b.game.corp.deck, card), mode != TrashNextAccess);
    }
}

#[test]
fn melies_hides_the_selected_campus_until_a_matching_success() {
    for server in ["rd", "hq", "archives", "no-run"] {
        let mut b = table();
        identity(&mut b, "melies_u_only_the_brightest");
        let old = discard(&mut b, "hedge_fund");
        start(&mut b, Corp);
        let campus = if server == "no-run" {
            "archives"
        } else {
            server
        };
        through(&mut b, |t| t.offers().iter().any(|a| a["mode"] == campus));
        b.choose(|r| r["mode"] == campus);
        turn(&mut b, Runner);
        let top = b.game.corp.deck[0].uid;
        assert_eq!(frame(&b, Corp)["choices"][0]["server"], campus);
        let other = frame(&b, Runner);
        assert!(other.get("choices").is_none());
        assert!(other["corp"]["identity"]["face"].is_null());
        if server == "no-run" {
            let credits = b.game.corp.credits;
            turn(&mut b, Corp);
            assert_eq!(b.game.corp.credits, credits + 1);
        } else {
            b.run(server);
            through(&mut b, pending);
            let recover = server != "rd";
            boolean(&mut b, recover);
            if recover {
                assert!(has(&b.game.corp.discard, top));
                choose(&mut b, old);
            }
            assert!(
                frame(&b, Runner)["corp"]["identity"]["face"]
                    .as_u64()
                    .is_some_and(|n| n > 0)
            );
            assert_eq!(has(&b.game.corp.hand, old), recover);
            assert_eq!(has(&b.game.corp.discard, old), !recover);
            assert_eq!(has(&b.game.corp.discard, top), recover);
            assert_eq!(has(&b.game.corp.deck, top), !recover);
        }
    }
}

#[test]
fn freedom_spends_the_selected_virus_before_the_optional_ctm_trace() {
    for trace in [true, false] {
        let mut b = table();
        let freedom = identity(&mut b, "freedom_khumalo_crypto_anarchist");
        identity(&mut b, "nbn_controlling_the_message");
        let first = install(&mut b, "leech", "");
        let second = install(&mut b, "leech", "");
        for uid in [first, second] {
            b.game.piece_mut(uid).unwrap().virus = 2;
        }
        let target = install(&mut b, "balanced_coverage", "new");
        run(&mut b, "remote1");
        let trash = Action::Encounter(crate::run::Choice::TrashWithVirus(freedom));
        through(&mut b, |t| t.game.actions().contains(&trash));
        exact(&mut b, trash);
        choose(&mut b, first);
        assert_eq!(b.game.piece(first).unwrap().virus, 1);
        assert_eq!(b.game.piece(second).unwrap().virus, 2);
        boolean(&mut b, trace);
        if trace {
            assert_eq!(frame(&b, Corp)["traceBid"]["base"], 4);
            amount(&mut b, 0);
            amount(&mut b, 0);
        }
        assert!(b.game.run.is_none());
        assert_eq!(b.game.runner.tags, u16::from(trace));
        assert!(has(&b.game.corp.discard, target));
    }
}

#[test]
fn esa_draws_and_sabotages_only_after_accepting_the_core_damage_response() {
    for take in [true, false] {
        let mut b = table();
        identity(&mut b, "esa_afontov_eco_insurrectionist");
        identity(&mut b, "thule_subsea_safety_below");
        top(&mut b, "offworld_office");
        run(&mut b, "rd");
        through(&mut b, pending);
        let hand = b.game.runner.hand.len();
        let size = b.game.corp.deck.len();
        boolean(&mut b, false);
        boolean(&mut b, take);
        assert_eq!(b.game.runner.core, 1);
        assert_eq!(b.game.runner.hand.len(), hand - usize::from(!take));
        if take {
            decline(&mut b)
        }
        assert_eq!(b.game.corp.deck.len(), size - 2 * usize::from(take));
    }
}

#[test]
fn expiring_employee_strike_requires_the_corp_to_keep_exactly_its_remote_limit() {
    use crate::corp_extra::orders::Choice::KeepRemote;
    for (print, limit) in [
        ("earth_station_sea_headquarters", 1),
        ("a_teia_ip_recovery", 2),
    ] {
        // An older recorded timing pin used to allow the excess remote
        // to stay. Even that position must now offer the removal choice.
        for (lost, recorded) in (0..=limit).map(|lost| (lost, false)).chain([(limit, true)]) {
            let mut b = if recorded {
                let position: crate::puzzle::Position = serde_json::from_value(serde_json::json!({
                    "id":"remote-limit", "side":"runner", "clicks":4, "solutionVersion":10,
                    "turns":2, "target":{"kind":"points"},
                    "corp":{"identity":"the_syndicate_profit_over_principle","credits":5,
                        "deck":["hedge_fund","hedge_fund"]},
                    "runner":{"identity":"the_catalyst_convention_breaker","credits":5,"deck":["diesel"]}
                })).unwrap();
                Board::start(
                    position.open_recording().unwrap(),
                    "puzzle/remote-limit".into(),
                )
            } else {
                table()
            };
            let mut remotes: Vec<_> = (0..limit)
                .map(|_| install(&mut b, "ice_wall", "new"))
                .collect();
            let extra = hand(&mut b, "pad_campaign");
            let target = (lost == 1).then(|| agenda(&mut b, "offworld_office", "remote1"));
            let op = hand(&mut b, "lag_time");
            // Only install the identity after the initial ice to avoid
            // firing A Teia while constructing the existing servers.
            identity(&mut b, print);
            let event = hand(&mut b, "employee_strike");
            if recorded {
                b.until_action();
            } else {
                start(&mut b, Runner);
            }
            choose(&mut b, event);
            turn(&mut b, Corp);
            let index = b
                .game
                .actions()
                .iter()
                .position(|a| {
                    matches!(a, Action::Install { uid, server: Some(site), .. }
                    if *uid == extra && site == "new")
                })
                .expect("install into a new remote");
            b.choose_index(index, None);
            remotes.push(extra);
            b.until_action();
            if let Some(p) = target {
                exact(&mut b, Action::Score(p));
            } else {
                choose(&mut b, op)
            }
            for (i, &uid) in remotes.iter().enumerate() {
                if i != lost {
                    let prompt = b.game.prompt.expect("remote limit decision");
                    assert_eq!(prompt.source, b.game.corp.identity.uid);
                    assert_eq!(prompt.effect, crate::Effect::KeepRemotes(limit as u8));
                    let name = site(&b, uid).to_owned();
                    exact(&mut b, Action::CorpChoice(KeepRemote(name)));
                }
            }
            if target.is_some() {
                assert_eq!(b.game.corp.credits, 12);
            }
            assert!(has(&b.game.runner.discard, event));
            for (i, uid) in remotes.into_iter().enumerate() {
                assert_eq!(has(&b.game.corp.discard, uid), i == lost);
                assert_eq!(b.game.installed().any(|p| p.uid == uid), i != lost);
            }
        }
    }
}

#[test]
fn jemison_advances_only_the_selected_copy_after_sacrifice() {
    let mut b = table();
    identity(&mut b, "jemison_astronautics_sacrifice_audacity_success");
    let target = install(&mut b, "offworld_office", "new");
    let keep = install(&mut b, "offworld_office", "new");
    let op = hand(&mut b, "sacrifice");
    let mut scored = copy(&mut b, "hostile_takeover");
    let uid = scored.uid;
    scored.faceup = true;
    b.game.corp.scored.push(scored);
    b.game.corp.points = 1;
    b.game.bad_pub = 1;
    start(&mut b, Corp);
    choose(&mut b, op);
    if b.offers().iter().any(|a| a["card"] == b.game.uid(uid)) {
        choose(&mut b, uid);
    }
    choose(&mut b, target);
    assert_eq!(b.game.piece(target).unwrap().advancement, 2);
    assert_eq!(b.game.piece(keep).unwrap().advancement, 0);
    assert_eq!(b.game.bad_pub, 0);
}

#[test]
fn scoring_an_older_agenda_can_place_power_reward_credits_deal_damage_install_or_move_ice() {
    for print in [
        "issuaq_adaptics_sustaining_diversity",
        "the_outfit_family_owned_and_operated",
        "jinteki_personal_evolution",
        "poetri_luxury_brands_all_the_rage",
        "leela_patel_trained_pragmatist",
        "tao_salonga_telepresence_magician",
    ] {
        let mut b = table();
        let target = agenda(&mut b, "hostile_takeover", "new");
        let first = install(&mut b, "ice_wall", "hq");
        let second = install(&mut b, "ice_wall", "rd");
        let pad = top(&mut b, "pad_campaign");
        top(&mut b, "hedge_fund");
        let me = identity(&mut b, print);
        start(&mut b, Corp);
        score(&mut b, target);
        if print.starts_with("issuaq") {
            assert_eq!(b.game.piece(me).unwrap().power, 1);
        }
        if print.starts_with("the") {
            assert_eq!(b.game.corp.credits, 15);
        }
        if print.starts_with("jinteki") {
            assert_eq!(b.game.runner.hand.len(), 4);
        }
        if print.starts_with("poetri") {
            choose(&mut b, pad);
            assert!(b.game.installed().any(|p| p.uid == pad));
        }
        if print.starts_with("leela") {
            choose(&mut b, first);
            assert!(has(&b.game.corp.hand, first));
        }
        if print.starts_with("tao") {
            choose(&mut b, first);
            assert_eq!(site(&b, first), "rd");
            assert_eq!(site(&b, second), "hq");
        }
    }
}

#[test]
fn a_faceup_remote_agenda_produces_the_correct_theft_reward() {
    for print in [
        "sportsmetal_go_big_or_go_home",
        "bangun_when_disaster_strikes",
        "new_angeles_sol_your_news",
        "jinteki_personal_evolution",
        "epiphany_analytica_nations_undivided",
    ] {
        let mut b = table();
        let target = install(&mut b, "oaktown_renovation", "new");
        let me = identity(&mut b, print);
        let current = discard(&mut b, "lag_time");
        run(&mut b, "remote1");
        through(&mut b, |t| has(&t.game.runner.scored, target));
        if print.starts_with("sportsmetal") {
            boolean(&mut b, true);
            assert_eq!(b.game.corp.credits, 7);
        }
        if print.starts_with("new_angeles") {
            choose(&mut b, current);
            assert_eq!(b.game.current(Corp).unwrap().uid, current);
        }
        if print.starts_with("epiphany") {
            assert_eq!(b.game.piece(me).unwrap().power, 1);
        }
        if print.starts_with("bangun") {
            assert_eq!(b.game.runner.tags, 1);
            assert_eq!(b.game.runner.hand.len(), 3);
        }
        if print.starts_with("jinteki") {
            assert_eq!(b.game.runner.hand.len(), 4);
        }
    }
}

#[test]
fn akiko_adds_access_only_on_a_matching_pair_of_psi_bids() {
    for same in [true, false] {
        let mut b = table();
        identity(&mut b, "akiko_nisei_head_case");
        top(&mut b, "hedge_fund");
        top(&mut b, "hedge_fund");
        run(&mut b, "rd");
        through(&mut b, |t| {
            t.offers().iter().any(|a| a["pickPurpose"] == "psiBid")
        });
        amount(&mut b, 1);
        amount(&mut b, i16::from(same));
        through(&mut b, |t| t.game.run.is_none());
        assert_eq!(b.accesses.len(), if same { 2 } else { 1 });
    }
}

#[test]
fn edward_kim_trashes_the_first_operation_without_spending_credits() {
    let mut b = table();
    let op = top(&mut b, "hedge_fund");
    identity(&mut b, "edward_kim_humanitys_hammer");
    run(&mut b, "rd");
    through(&mut b, |t| has(&t.game.corp.discard, op));
    assert_eq!(b.game.runner.credits, 5);
}

#[test]
fn a_runner_trash_pays_rene_and_funds_epiphanys_next_ice_install() {
    let mut b = table();
    let me = identity(&mut b, "epiphany_analytica_nations_undivided");
    identity(&mut b, "rene_loup_arcemont_party_animal");
    install(&mut b, "pad_campaign", "new");
    let ice = top(&mut b, "ice_wall");
    top(&mut b, "hedge_fund");
    run(&mut b, "remote1");
    through(&mut b, |t| {
        t.offers().iter().any(|a| a["access"] == "trash")
    });
    b.choose(|a| a["access"] == "trash");
    assert_eq!(b.game.runner.hand.len(), 6);
    assert_eq!(b.game.runner.credits, 2);
    assert_eq!(b.game.piece(me).unwrap().power, 1);
    turn(&mut b, Corp);
    choose(&mut b, me);
    choose(&mut b, ice);
    b.choose(|r| r["server"] == "rd" || r["mode"] == "rd");
    assert_eq!(site(&b, ice), "rd");
    assert_eq!(b.game.piece(me).unwrap().power, 0);
}

mod passives;

mod outcomes;
mod windows;

mod recovery;
