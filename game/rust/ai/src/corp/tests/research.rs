//! A selected prefix is visible through the current question and the
//! deciding player's memory, even in puzzles with no registered lists.
use super::office::Office;
use crate::tests::pilot::registered;
use trace7_rules::observation::PickPurpose;
use trace7_rules::{
    Action, Phase, Piece,
    Side::{Corp, Runner},
    id, run,
};

fn position(seed: &str, corp: &str, runner: &str) -> Office {
    let mut t = Office::deal(seed, corp, runner);
    t.opponent = registered(runner);
    let c = &mut t.game.corp;
    c.deck.append(&mut c.hand);
    t
}
fn take(t: &mut Office, print: &str) -> Piece {
    let pile = &mut t.game.corp.deck;
    let i = pile
        .iter()
        .position(|p| p.id.name() == print)
        .unwrap_or_else(|| panic!("Missing {print}"));
    pile.remove(i)
}
fn hq(t: &mut Office, prints: &[&str]) {
    for p in prints {
        let card = take(t, p);
        t.game.corp.hand.push(card);
    }
}
fn top(t: &mut Office, prints: &[&str]) {
    let cards = prints.iter().map(|p| take(t, p)).collect::<Vec<_>>();
    t.game.corp.deck.splice(..0, cards);
}
fn activate(t: &mut Office, print: &str, site: &str) {
    // Replace a placed fixture with the matching registration copy.
    let mut piece = take(t, print);
    let uid = t.live(print, site);
    piece.rezzed = true;
    piece.faceup = true;
    piece.installed = t.game.serial;
    *t.game.piece_mut(uid).unwrap() = piece;
}
fn start(t: &mut Office) {
    t.apply(Action::Keep);
    t.apply(Action::Keep);
    t.ai_both_until(35, |t| t.game.phase == Phase::Action);
}
fn names(pile: &[Piece]) -> Vec<&'static str> {
    pile.iter().map(|p| p.id.name()).collect()
}

// research:34
#[test]
fn an_active_recycler_keeps_income_safe_during_an_agenda_flood() {
    for safe in [false, true] {
        let mut t = position("research", "adv-jinteki", "adv-criminal");
        if safe {
            activate(&mut t, "spin_doctor", "new");
        }
        t.game.runner.points = t.game.goal - 3;
        t.game.corp.identity.power = 2;
        t.game.corp.credits = 2;
        hq(&mut t, &["see_how_they_run", "longevity_serum"]);
        top(
            &mut t,
            &[
                "fujii_asset_retrieval",
                "nico_campaign",
                "fujii_asset_retrieval",
                "palisade",
            ],
        );
        start(&mut t);
        assert_eq!(
            names(&t.game.corp.discard),
            [if safe {
                "fujii_asset_retrieval"
            } else {
                "nico_campaign"
            }],
            "safe {safe}"
        );
        assert_eq!(names(&t.game.corp.hand).contains(&"nico_campaign"), safe);
    }
}
#[test]
fn draw_past_an_agenda_only_when_the_runner_can_reach_through_the_cover() {
    for event in ["eye_for_an_eye", "trick_shot"] {
        let mut t = position("research", "adv-nbn", "adv-anarch");
        t.opponent.remove(&id("finality").unwrap());
        t.opponent.insert(id(event).unwrap(), 3);
        for p in t.game.runner.deck.iter_mut() {
            if p.id.name() == "finality" {
                p.id = id(event).unwrap();
            }
        }
        for p in t.game.runner.hand.iter_mut() {
            if p.id.name() == "finality" {
                p.id = id(event).unwrap();
            }
        }
        t.game.runner.credits = 10;
        activate(&mut t, "federal_fundraising", "new");
        t.game.corp.credits = 0;
        hq(&mut t, &["kingmaking", "tomorrows_headline"]);
        top(&mut t, &["kingmaking", "palisade", "predictive_planogram"]);
        start(&mut t);
        let c = &t.game.corp;
        let mut added = names(&c.hand[2..]);
        if event == "eye_for_an_eye" {
            assert_eq!(added, ["predictive_planogram"]);
            assert_eq!(names(&c.deck[..2]), ["palisade", "kingmaking"]);
        } else {
            added.sort();
            assert_eq!(added, ["kingmaking", "predictive_planogram"]);
            assert_eq!(c.deck[0].id.name(), "palisade");
        }
    }
}
#[test]
fn knowledge_seeker_covers_both_accesses_with_non_agendas() {
    let mut t = position("research", "adv-nbn", "adv-criminal");
    t.own.insert(id("knowledge_seeker").unwrap(), 1);
    t.top("knowledge_seeker");
    activate(&mut t, "knowledge_seeker", "rd");
    top(
        &mut t,
        &["kingmaking", "tomorrows_headline", "palisade", "hedge_fund"],
    );
    t.game.active = Runner;
    t.game.side = Runner;
    t.game.phase = Phase::Action;
    t.game.runner.clicks = 4;
    t.apply(Action::Run("rd".into()));
    run::extra_access(&mut t.game, 1).unwrap();
    t.ai_both_until(35, |t| t.game.run.is_none());
    let mut shown = names(&t.game.corp.deck[..2]);
    shown.sort();
    assert_eq!(shown, ["hedge_fund", "palisade"]);
}

#[test]
fn closed_list_ordering_buries_an_agenda_below_three_identical_covers() {
    // A puzzle opponent knows the inspected cards. The TypeScript fallback
    // tied every pick without a public opponent list and chose alphabetically.
    let mut t = Office::new();
    t.practice = false;
    t.live("knowledge_seeker", "hq");
    let prize = t.top("bellona");
    super::rez_review::attack(&mut t, "hq");
    t.ai_both_until(35, |t| t.game.side == Corp && t.game.phase == Phase::Choice);
    for remaining in (2..=4).rev() {
        let menu = t.observe();
        assert_eq!(menu.offers.len(), remaining);
        assert!(
            menu.offers
                .iter()
                .any(|o| o.id == Some(id("bellona").unwrap()))
        );
        let pick = t.step();
        assert_eq!(pick.pick_purpose, Some(PickPurpose::Order));
        assert_eq!(pick.id, Some(id("hedge_fund").unwrap()));
    }
    assert_eq!(t.game.corp.deck[3].uid, prize);
}

#[test]
fn keep_both_damage_operations_only_when_they_can_flatline_now() {
    for (tags, bank, lethal) in [(1, 6, false), (2, 4, false), (2, 6, true)] {
        let mut t = position("research", "adv-jinteki", "adv-criminal");
        t.own.insert(id("end_of_the_line").unwrap(), 2);
        for _ in 0..2 {
            t.top("end_of_the_line");
        }
        t.game.runner.tags = tags;
        t.game.corp.credits = bank;
        t.game.corp.identity.power = 2;
        top(
            &mut t,
            &[
                "end_of_the_line",
                "fujii_asset_retrieval",
                "end_of_the_line",
                "palisade",
            ],
        );
        start(&mut t);
        assert_eq!(
            names(&t.game.corp.discard),
            [if lethal {
                "fujii_asset_retrieval"
            } else {
                "end_of_the_line"
            }],
            "tags {tags}, bank {bank}"
        );
    }
}

fn filter(match_point: bool) -> Office {
    let mut t = position("damage filter", "nrdb92328", "adv-anarch");
    if match_point {
        for _ in 0..2 {
            let agenda = take(&mut t, "fujii_asset_retrieval");
            t.game.corp.points += agenda.id.card().points.unwrap();
            t.game.corp.scored.push(agenda);
        }
        hq(&mut t, &["false_lead", "see_how_they_run"]);
    }
    top(
        &mut t,
        &[
            "moon_pool",
            "phat_gioan_baotixita",
            "fujii_asset_retrieval",
            "hedge_fund",
        ],
    );
    t.game.corp.identity.power = 2;
    t.game.corp.credits = 7;
    t.apply(Action::Keep);
    t.apply(Action::Keep);
    t.ai_both_until(40, |t| {
        t.game.winner.is_some()
            || t.game.active != Corp
            || !match_point && !t.game.corp.discard.is_empty()
    });
    t
}
#[test]
fn keep_a_first_damage_asset_over_a_speculative_recycler() {
    let t = filter(false);
    assert_eq!(t.game.corp.discard[0].id.name(), "moon_pool");
    assert!(names(&t.game.corp.hand).contains(&"phat_gioan_baotixita"));
}
#[test]
fn keep_the_recycler_instead_for_a_winning_score() {
    let t = filter(true);
    assert_eq!(t.game.corp.discard[0].id.name(), "phat_gioan_baotixita");
    assert!(names(&t.game.corp.scored).contains(&"false_lead"));
    assert_eq!(t.game.winner, Some(Corp));
}
