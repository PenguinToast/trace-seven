//! Mixed-seat decisions with the actual copies from the preset lists.
//! The reference calls choose(project(side)) with only the acting seat’s own deck list.
use super::office::Office;
use crate::{Memory, Offer};
use trace7_rules::{
    Action, Kind, Phase, Piece, Server,
    Side::{self, Corp, Runner},
    Uid,
    cards::Modifier,
    definition, id,
};

struct Practice {
    table: Office,
    runner: crate::List,
}

impl std::ops::Deref for Practice {
    type Target = Office;
    fn deref(&self) -> &Self::Target {
        &self.table
    }
}
impl std::ops::DerefMut for Practice {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.table
    }
}
impl Practice {
    fn ai_both_until(&mut self, limit: usize, done: impl Fn(&Practice) -> bool) {
        let mut memory = Memory::default();
        for _ in 0..limit {
            if done(self) || self.game.winner.is_some() {
                break;
            }
            respond(self, &mut memory);
        }
        assert!(done(self), "stalled at {:?}", self.game.phase);
    }
}

fn deal(seed: &str, corp: &str, runner: &str) -> Practice {
    Practice {
        table: Office::deal(seed, corp, runner),
        runner: crate::tests::pilot::registered(runner),
    }
}

fn keep(t: &mut Office) {
    t.apply(Action::Keep);
    t.apply(Action::Keep);
}

fn action(t: &mut Office) {
    for _ in 0..32 {
        match t.game.phase {
            Phase::Action => return,
            Phase::Response if t.game.can_combine() => t.game.combine().unwrap(),
            _ => t.pass(),
        }
    }
    panic!("no action step");
}

fn start(seed: &str, corp: &str, runner: &str) -> Practice {
    let mut t = deal(seed, corp, runner);
    keep(&mut t);
    action(&mut t);
    t
}

fn hand<const N: usize>(t: &mut Office, seat: Side, prints: [&str; N]) -> [Uid; N] {
    let player = t.game.player_mut(seat);
    player.deck.append(&mut player.hand);
    prints.map(|print| {
        let i = player
            .deck
            .iter()
            .position(|p| p.id.name() == print)
            .unwrap_or_else(|| panic!("missing {print}"));
        let p = player.deck.remove(i);
        let uid = p.uid;
        player.hand.push(p);
        uid
    })
}

fn take(t: &mut Office, seat: Side, uid: Uid) -> Piece {
    let hand = &mut t.game.player_mut(seat).hand;
    let i = hand.iter().position(|p| p.uid == uid).unwrap();
    hand.remove(i)
}

// Fixture placement waives setup payments. The subsequent plays and
// all activated abilities run through the normal engine menu.
fn place(t: &mut Office, uid: Uid, site: &str, rezzed: bool) {
    let mut card = take(t, Corp, uid);
    card.installed = t.game.serial;
    card.rezzed = rezzed;
    card.faceup = rezzed
        || card.installs_faceup()
        || definition(t.game.corp.identity.id).is_some_and(|d| {
            d.modifiers
                .contains(&Modifier::OfferFaceup(card.id.card().kind))
        });
    let room = if site == "new" {
        let name = format!("remote{}", t.game.next_remote);
        t.game.next_remote += 1;
        t.game.servers.push(Server::new(name));
        t.game.servers.last_mut().unwrap()
    } else {
        t.game.server_mut(site).unwrap()
    };
    if card.id.card().kind == Kind::Ice {
        room.ice.push(card)
    } else {
        room.root.push(card)
    }
}
fn rig(t: &mut Office, uid: Uid) {
    let mut card = take(t, Runner, uid);
    card.faceup = true;
    card.installed = t.game.serial;
    t.game.rig.push(card);
}
fn credits(t: &mut Office, n: usize) {
    for _ in 0..n {
        action(t);
        t.apply(Action::Credit);
    }
}
fn runner_turn(t: &mut Office) {
    credits(t, 3);
    action(t);
    t.apply(Action::EndTurn);
    action(t);
    assert_eq!(t.game.active, Runner);
}

fn play(t: &mut Office, uid: Uid) {
    action(t);
    let handle = t.handle(uid);
    t.choose(|a| a.kind == "play" && a.card == handle);
}

fn destination(t: &mut Office, server: &str) {
    t.choose(|a| a.server.as_deref().or(a.mode.as_deref()) == Some(server));
}

fn respond(t: &mut Practice, m: &mut Memory) -> Offer {
    if t.game.phase == Phase::Response && t.game.can_combine() {
        t.game.combine().unwrap();
    }
    let v = t.observe();
    let memory = if t.game.side == Corp { &t.memory } else { &*m };
    let mut context = t.context();
    context.own = Some(if t.game.side == Corp {
        &t.own
    } else {
        &t.runner
    });
    context.opponent = None;
    let next = crate::decide(&v, memory, context).unwrap();
    if t.game.side == Corp {
        t.memory = next.memory;
    } else {
        *m = next.memory;
    }
    let a = t.game.actions()[next.index].clone();
    t.apply(a);
    v.offers.into_iter().nth(next.index).unwrap()
}
fn finish(t: &mut Practice, m: &mut Memory) {
    for _ in 0..60 {
        if t.game.run.is_none() || t.game.winner.is_some() {
            return;
        }
        respond(t, m);
    }
    panic!("stalled in {:?}", t.game.phase)
}
fn discarded(t: &Office, uid: Uid) -> bool {
    t.game.runner.discard.iter().any(|p| p.uid == uid)
}
fn stolen(t: &Office, uid: Uid) -> bool {
    t.game.runner.scored.iter().any(|p| p.uid == uid)
}

#[test]
fn draw_before_installing_the_last_card_then_sabotage_from_core_damage() {
    let mut t = start("marrow safety", "adv-nbn", "adv-anarch");
    hand(&mut t, Corp, ["palisade"]);
    let [marrow] = hand(&mut t, Runner, ["marrow"]);
    t.game.runner.credits = 10;
    runner_turn(&mut t);
    respond(&mut t, &mut Memory::default());
    assert_eq!(t.game.runner.hand.len(), 2);
    assert!(t.game.runner.hand.iter().any(|p| p.uid == marrow));
    let mut m = Memory::default();
    for _ in 0..60 {
        if t.game.corp.discard.len() == 2 || t.game.winner.is_some() {
            break;
        }
        respond(&mut t, &mut m);
    }
    assert_eq!(t.game.corp.discard.len(), 2);
    assert!(t.game.rig.iter().any(|p| p.uid == marrow));
    assert_eq!(t.game.runner.core, 1);
    assert_eq!(t.game.winner, None);
}

#[test]
fn keep_the_tutored_breaker_in_hand_instead_of_a_lethal_install() {
    let mut t = start("begemot safety", "adv-nbn", "adv-anarch");
    hand(&mut t, Corp, ["palisade"]);
    let [favor] = hand(&mut t, Runner, ["mutual_favor"]);
    t.game.runner.credits = 10;
    runner_turn(&mut t);
    t.apply(Action::Run("archives".into()));
    t.ai_both_until(60, |t| t.game.run.is_none());
    play(&mut t, favor);
    let answer = t
        .game
        .runner
        .deck
        .iter()
        .find(|p| p.id.name() == "begemot")
        .unwrap()
        .uid;
    t.choose(|a| a.id == id("begemot").ok());
    respond(&mut t, &mut Memory::default());
    assert_eq!(
        t.game.runner.hand.iter().map(|p| p.uid).collect::<Vec<_>>(),
        [answer]
    );
    assert_eq!(t.game.winner, None);
}

#[test]
fn deploy_a_search_program_mid_encounter_and_keep_the_permanent_breaker() {
    let mut t = start("wet paint", "adv-weyland", "adv-shaper");
    let [wall, prize] = hand(&mut t, Corp, ["maskirovka", "greenmail"]);
    let [code, _] = hand(&mut t, Runner, ["self_modifying_code", "conduit"]);
    place(&mut t, wall, "hq", true);
    t.game.runner.credits = 6;
    runner_turn(&mut t);
    t.apply(Action::Run("hq".into()));
    finish(&mut t, &mut Memory::default());
    assert!(t.game.run.is_none());
    assert!(discarded(&t, code));
    assert!(stolen(&t, prize));
    assert_eq!(t.game.runner.credits, 0);
    assert_eq!(t.game.rig[0].id, id("gauss").unwrap());
}

#[test]
fn swap_the_search_program_for_the_affordable_breaker_from_the_heap() {
    let mut t = start("heap rescue", "adv-weyland", "adv-shaper");
    let [wall, prize] = hand(&mut t, Corp, ["maskirovka", "greenmail"]);
    let [chip, code, gauss, euler] = hand(
        &mut t,
        Runner,
        ["simulchip", "self_modifying_code", "gauss", "euler"],
    );
    place(&mut t, wall, "hq", true);
    for uid in [gauss, euler] {
        let card = take(&mut t, Runner, uid);
        t.game.runner.discard.push(card);
    }
    t.game.runner.credits = 3;
    runner_turn(&mut t);
    play(&mut t, code);
    play(&mut t, chip);
    action(&mut t);
    t.apply(Action::Run("hq".into()));
    finish(&mut t, &mut Memory::default());
    assert!(t.game.run.is_none() && stolen(&t, prize));
    assert!(discarded(&t, chip) && discarded(&t, code));
    assert!(t.game.rig.iter().any(|p| p.uid == gauss));
    assert_eq!(t.game.runner.credits, 0);
}

#[test]
fn bypass_twice_derez_the_outer_layer_and_access_both_agendas() {
    let mut t = start("blind spot", "adv-weyland", "adv-criminal");
    let [inner, outer, _, _] = hand(
        &mut t,
        Corp,
        ["maskirovka", "afshar", "greenmail", "greenmail"],
    );
    let [cap, event] = hand(&mut t, Runner, ["capybara", "s_dobrado"]);
    for uid in [inner, outer] {
        place(&mut t, uid, "hq", true);
    }
    rig(&mut t, cap);
    t.game.corp.points = 4;
    runner_turn(&mut t);
    play(&mut t, event);
    destination(&mut t, "hq");
    finish(&mut t, &mut Memory::default());
    assert!(t.game.run.is_none());
    assert_eq!(t.game.runner.scored.len(), 2);
    assert_eq!(t.game.runner.clicks, 2);
    assert!(t.game.runner.removed.iter().any(|p| p.uid == cap));
    assert!(t.piece(inner).rezzed && !t.piece(outer).rezzed);
}

#[test]
fn a_second_bypass_requires_an_unspent_click_refund_on_the_last_click() {
    for spent in [false, true] {
        let mut t = start("swift entry", "adv-weyland", "adv-criminal");
        let cards = hand(
            &mut t,
            Corp,
            [
                "maskirovka",
                "afshar",
                "tree_line",
                "tree_line",
                "tree_line",
                "greenmail",
                "greenmail",
            ],
        );
        for (i, uid) in cards[..5].iter().enumerate() {
            place(&mut t, *uid, if i < 2 { "hq" } else { "rd" }, true);
        }
        let (swift, event, tread) = if spent {
            let [swift, event, _, _, tread] = hand(
                &mut t,
                Runner,
                ["swift", "s_dobrado", "capybara", "reprise", "tread_lightly"],
            );
            (swift, event, Some(tread))
        } else {
            let [swift, event, _, _] = hand(
                &mut t,
                Runner,
                ["swift", "s_dobrado", "capybara", "reprise"],
            );
            (swift, event, None)
        };
        rig(&mut t, swift);
        t.game.runner.credits = 10;
        t.game.corp.points = 4;
        runner_turn(&mut t);
        if let Some(tread) = tread {
            play(&mut t, tread);
            destination(&mut t, "archives");
            t.ai_both_until(60, |t| t.game.run.is_none());
            assert_eq!(t.game.runner.clicks, 4);
        }
        credits(&mut t, 3);
        action(&mut t);
        let mut m = Memory::default();
        respond(&mut t, &mut m);
        assert_eq!(t.game.runner.hand.iter().any(|p| p.uid == event), spent);
        if spent {
            continue;
        }
        respond(&mut t, &mut m);
        assert_eq!(t.game.run.as_ref().map(|r| r.server.as_str()), Some("hq"));
        finish(&mut t, &mut m);
        assert_eq!(t.game.runner.scored.len(), 2);
        assert_eq!(t.game.runner.clicks, 0);
    }
}

#[test]
fn every_level_draws_before_a_lethal_faceup_access_and_clears_the_tag() {
    for level in 0..=2 {
        let mut t = start("controlled demolition", "adv-weyland", "adv-shaper");
        t.level = level;
        let [prize] = hand(&mut t, Corp, ["greenmail"]);
        hand(&mut t, Runner, ["gauss"]);
        place(&mut t, prize, "new", false);
        assert!(t.piece(prize).faceup);
        runner_turn(&mut t);
        let mut m = Memory::default();
        respond(&mut t, &mut m);
        assert_eq!(t.game.runner.hand.len(), 2, "level {level}");
        credits(&mut t, 1);
        action(&mut t);
        let room = t.site(prize);
        t.apply(Action::Run(room));
        finish(&mut t, &mut m);
        assert!(stolen(&t, prize));
        assert_eq!(t.game.runner.tags, 1);
        action(&mut t);
        respond(&mut t, &mut m);
        assert_eq!(t.game.runner.tags, 0);
    }
}

#[test]
fn preserve_the_larger_agenda_through_the_draws_then_fast_score_both() {
    let mut t = deal("prime time", "adv-nbn", "adv-criminal");
    let [holo, funds, king, small, ice, other] = hand(
        &mut t,
        Corp,
        [
            "the_holo_man",
            "federal_fundraising",
            "kingmaking",
            "oracle_thinktank",
            "ping",
            "ping",
        ],
    );
    // A protected room is tempting, but only the next room can pay
    // for this score before the Runner gets a turn.
    place(&mut t, other, "new", true);
    place(&mut t, holo, "new", false);
    place(&mut t, funds, "new", true);
    for uid in [ice, small, king] {
        let p = take(&mut t, Corp, uid);
        t.game.corp.deck.insert(0, p);
    }
    t.game.corp.identity.power = 1;
    t.game.corp.credits = 7;
    keep(&mut t);
    t.ai_both_until(60, |t| t.game.corp.points == 3 || t.game.active == Runner);
    assert!(t.scored(king) && t.scored(small));
    assert_eq!(t.game.corp.credits, 0);
}

#[test]
fn move_the_rezzed_defense_out_of_rd_to_cover_the_new_agenda() {
    let mut t = deal("seis", "adv-jinteki", "adv-criminal");
    let [seis, prize] = hand(&mut t, Corp, ["adrian_seis", "fujii_asset_retrieval"]);
    place(&mut t, seis, "rd", false);
    place(&mut t, prize, "new", false);
    keep(&mut t);
    action(&mut t);
    t.ai_both_until(60, |t| t.game.active == Runner);
    assert!(t.piece(seis).rezzed);
    assert_eq!(t.site(seis), t.site(prize));
}

#[test]
fn discard_a_three_pointer_on_the_last_click_then_score_it_from_archives() {
    let mut t = start("gene bank", "adv-jinteki", "adv-criminal");
    let [anemone, regenesis, fujii, _] = hand(
        &mut t,
        Corp,
        [
            "anemone",
            "regenesis",
            "fujii_asset_retrieval",
            "hedge_fund",
        ],
    );
    place(&mut t, anemone, "hq", false);
    place(&mut t, regenesis, "new", false);
    runner_turn(&mut t);
    credits(&mut t, 3);
    action(&mut t);
    t.apply(Action::Run("hq".into()));
    t.ai_both_until(60, |t| t.game.run.is_none());
    assert!(t.game.corp.discard.iter().any(|p| p.uid == fujii));
    assert!(t.game.corp.identity.power >= 2);
    t.ai_both_until(60, |t| t.game.corp.points >= 4 || t.game.turn >= 3);
    assert!(t.scored(regenesis) && t.scored(fujii));
    assert_eq!(t.game.corp.points, 4);
}

#[test]
fn rez_the_tutor_before_scoring_to_find_the_second_lethal_operation() {
    let mut t = deal("malapert", "adv-weyland", "adv-criminal");
    let [vault, greenmail, _] = hand(
        &mut t,
        Corp,
        ["malapert_data_vault", "greenmail", "end_of_the_line"],
    );
    place(&mut t, vault, "new", false);
    let room = t.site(vault);
    place(&mut t, greenmail, &room, false);
    // This fixture declines the optional faceup installation.
    t.game.piece_mut(greenmail).unwrap().faceup = false;
    t.game.piece_mut(greenmail).unwrap().advancement = 2;
    t.game.runner.tags = 2;
    keep(&mut t);
    t.ai_both_until(60, |t| t.game.winner.is_some() || t.game.active == Runner);
    assert!(t.scored(greenmail));
    assert_eq!(t.game.winner, Some(Corp));
    assert_eq!(t.game.reason.as_deref(), Some("flatline"));
}

#[test]
fn install_a_program_to_pay_for_the_winning_steal_before_bangun_hits() {
    let mut t = start("drone payment", "adv-weyland", "adv-shaper");
    let [prize] = hand(&mut t, Corp, ["sds_drone_deployment"]);
    let [conduit, _, _] = hand(&mut t, Runner, ["conduit", "sure_gamble", "sure_gamble"]);
    place(&mut t, prize, "new", false);
    t.game.runner.points = 4;
    runner_turn(&mut t);
    credits(&mut t, 2);
    action(&mut t);
    let mut m = Memory::default();
    respond(&mut t, &mut m);
    assert!(t.game.rig.iter().any(|p| p.uid == conduit));
    for _ in 0..36 {
        if t.game.winner.is_some() {
            break;
        }
        respond(&mut t, &mut m);
    }
    assert_eq!(t.game.winner, Some(Runner));
    assert!(discarded(&t, conduit));
    assert!(stolen(&t, prize));
}

#[test]
fn last_click_tag_punishment_is_worth_risking_only_at_match_point() {
    for leader in [None, Some(Runner), Some(Corp)] {
        let mut t = start("last click", "adv-weyland", "adv-shaper");
        let [prize, _] = hand(&mut t, Corp, ["greenmail", "end_of_the_line"]);
        hand(&mut t, Runner, ["unity", "gauss", "carmen"]);
        place(&mut t, prize, "new", false);
        if let Some(side) = leader {
            t.game.player_mut(side).points = 6;
        }
        runner_turn(&mut t);
        credits(&mut t, 3);
        action(&mut t);
        let mut m = Memory::default();
        respond(&mut t, &mut m);
        finish(&mut t, &mut m);
        assert_eq!(stolen(&t, prize), leader.is_some(), "leader {leader:?}");
        match leader {
            None => assert_eq!(t.game.runner.tags, 0),
            Some(Runner) => assert_eq!(t.game.winner, Some(Runner)),
            _ => {}
        }
    }
}

fn tag_run(seed: &str, grip: [&str; 3], points: i16, credits_before: i16) -> i16 {
    let mut t = start(seed, "adv-weyland", "adv-shaper");
    let [prize, _] = hand(&mut t, Corp, ["greenmail", "end_of_the_line"]);
    hand(&mut t, Runner, grip);
    place(&mut t, prize, "new", false);
    t.game.runner.points = points;
    t.game.runner.credits = credits_before;
    runner_turn(&mut t);
    credits(&mut t, 1);
    let mut m = Memory::default();
    for _ in 0..48 {
        if t.game.runner.clicks == 0 && t.game.run.is_none() || t.game.winner.is_some() {
            break;
        }
        respond(&mut t, &mut m);
    }
    assert!(stolen(&t, prize));
    assert_eq!(t.game.runner.tags, 0);
    t.game.runner.credits
}
#[test]
fn fund_the_steal_to_clear_a_tag_and_keep_eight_credits_at_threat_four() {
    assert!(tag_run("after the steal0", ["unity", "gauss", "sure_gamble"], 3, 5) >= 8);
}
#[test]
fn earn_the_missing_credit_to_remove_a_tag_after_stealing_with_one_credit() {
    assert_eq!(tag_run("cleanup", ["unity", "gauss", "carmen"], 0, 0), 0);
}
