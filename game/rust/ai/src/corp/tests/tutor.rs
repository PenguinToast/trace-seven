//! A search decision commits its target to the actual question. Forecasts
//! below are checked alongside the cards selected by a complete native turn.
use super::office::{Office, pool};
use crate::{
    Seat,
    tactics::{discovery::Play, search::SearchLine},
};
use trace7_rules::{Action, Phase, PrintId, Side::Corp, Uid, id};

fn print(name: &str) -> PrintId {
    id(name).unwrap()
}

fn scored(t: &mut Office, name: &str, advancement: i16) -> Uid {
    let uid = t.put(name, "new");
    t.game.piece_mut(uid).unwrap().advancement = advancement;
    t.apply(Action::Score(uid));
    t.settle();
    assert!(t.scored(uid));
    t.memory = Default::default();
    uid
}
fn tagged(charges: i16) -> (Office, Uid) {
    let mut t = Office::new();
    t.identity("nbn_making_news");
    let uid = scored(&mut t, "project_atlas", 3 + charges);
    t.game.runner.tags = 1;
    t.game.corp.clicks = 2;
    t.game.corp.credits = 2;
    for _ in 0..5 {
        t.add("sure_gamble");
    }
    (t, uid)
}

struct Pick {
    card: Option<PrintId>,
    search: Option<SearchLine>,
}

fn turn(t: &mut Office) -> Vec<Pick> {
    let mut picks = Vec::new();
    for _ in 0..90 {
        if t.game.winner.is_some() || t.game.active != Corp || t.game.phase == Phase::End {
            break;
        }
        if t.game.phase == Phase::Response && t.game.can_combine() {
            t.game.combine().unwrap();
            continue;
        }
        if t.game.side != Corp {
            let menu = t.game.actions();
            let index = menu
                .iter()
                .position(|a| matches!(a, Action::Continue))
                .unwrap_or(0);
            t.apply(menu[index].clone());
            continue;
        }
        let v = t.observe();
        let seat = Seat::new(&v, &t.memory, t.context());
        let i = crate::decide(&v, &t.memory, t.context()).unwrap().index;
        let search = seat.search_finish().filter(|line| line.first == i);
        let chosen = t.step();
        picks.push(Pick {
            card: chosen.id,
            search,
        });
    }
    assert!(t.game.winner.is_some() || t.game.active != Corp || t.game.phase == Phase::End);
    assert!(!t.memory.intent.has_tutor_goal());
    picks
}

#[test]
fn search_for_the_multiplier_enabler_before_spending_the_two_clicks() {
    let (mut t, _) = tagged(1);
    t.add("high_profile_target");
    t.top("big_brother");
    t.top("scorched_earth");
    t.own = pool(&[
        ("hedge_fund", 8),
        ("project_atlas", 1),
        ("high_profile_target", 1),
        ("big_brother", 1),
        ("scorched_earth", 1),
    ]);
    let picks = turn(&mut t);
    assert_eq!(
        picks[0].search.as_ref().unwrap().title,
        print("big_brother")
    );
    assert_eq!(picks[1].card, Some(print("big_brother")));
    assert_eq!(t.game.winner, Some(Corp));
}

#[test]
fn one_counter_cannot_pay_for_two_separate_searches() {
    for charges in [1, 2] {
        let (mut t, atlas) = tagged(charges);
        t.top("big_brother");
        t.top("high_profile_target");
        t.own = pool(&[
            ("hedge_fund", 8),
            ("project_atlas", 1),
            ("high_profile_target", 1),
            ("big_brother", 1),
        ]);
        let picks = turn(&mut t);
        if charges == 1 {
            assert!(
                picks
                    .iter()
                    .filter_map(|p| p.search.as_ref())
                    .all(|s| s.searches.len() < 2)
            );
            assert_ne!(t.game.winner, Some(Corp));
            continue;
        }
        let f = picks[0].search.as_ref().unwrap();
        let mut titles = f.searches.iter().map(|id| id.name()).collect::<Vec<_>>();
        titles.sort_unstable();
        assert_eq!(titles, ["big_brother", "high_profile_target"]);
        assert_eq!(f.searches[0], f.title);
        assert!(f.sequence.ends_with(&[
            Play::Operation(print("big_brother")),
            Play::Operation(print("high_profile_target"))
        ]));
        assert_eq!(t.piece(atlas).agenda, 0);
        assert_eq!(t.game.winner, Some(Corp));
    }
}

#[test]
fn use_one_free_search_when_basic_advances_already_win() {
    let mut t = Office::new();
    scored(&mut t, "project_atlas", 4);
    t.game.corp.points += t.game.goal - 3;
    t.game.corp.clicks = 3;
    t.game.corp.credits = 6;
    t.add("fast_track");
    t.top("biotic_labor");
    t.top("clone_retirement");
    t.own = pool(&[
        ("hedge_fund", 8),
        ("project_atlas", 1),
        ("fast_track", 1),
        ("biotic_labor", 1),
        ("clone_retirement", 1),
    ]);
    let picks = turn(&mut t);
    assert_eq!(picks[0].card, Some(print("project_atlas")));
    assert!(
        t.game
            .corp
            .scored
            .iter()
            .any(|a| a.id == print("clone_retirement"))
    );
    assert!(t.game.corp.hand.iter().any(|c| c.id == print("fast_track")));
    assert!(
        t.game
            .corp
            .deck
            .iter()
            .any(|c| c.id == print("biotic_labor"))
    );
    assert_eq!(t.game.winner, Some(Corp));
}

#[test]
fn keep_the_unrestricted_tutor_for_the_hit_when_both_searches_are_required() {
    let mut t = Office::new();
    t.identity("nbn_making_news");
    scored(&mut t, "project_atlas", 4);
    scored(&mut t, "astroscript_pilot_program", 3);
    t.game.goal = 7;
    t.game.corp.clicks = 3;
    t.game.corp.credits = 7;
    for _ in 0..3 {
        t.add("sure_gamble");
    }
    t.add("fast_track");
    t.add("biotic_labor");
    t.top("breaking_news");
    t.top("high_profile_target");
    t.own = pool(&[
        ("hedge_fund", 8),
        ("project_atlas", 1),
        ("astroscript_pilot_program", 1),
        ("fast_track", 1),
        ("biotic_labor", 1),
        ("breaking_news", 1),
        ("high_profile_target", 1),
    ]);
    let picks = turn(&mut t);
    let mut search = picks
        .iter()
        .filter_map(|p| Some((p.card?.name(), p.search.as_ref()?.title.name())))
        .collect::<Vec<_>>();
    search.sort_unstable();
    assert_eq!(
        search,
        [
            ("fast_track", "breaking_news"),
            ("project_atlas", "high_profile_target")
        ]
    );
    assert_eq!(
        picks[0].search.as_ref().unwrap().sequence.last(),
        Some(&Play::Operation(print("high_profile_target")))
    );
    assert_eq!(t.game.winner, Some(Corp));
    assert!(t.game.corp.points < t.game.goal);
}

#[test]
fn prefer_the_tag_on_score_when_either_agenda_is_reachable() {
    let mut t = Office::new();
    t.identity("nbn_making_news");
    scored(&mut t, "astroscript_pilot_program", 3);
    t.game.corp.clicks = 3;
    t.game.corp.credits = 7;
    for _ in 0..3 {
        t.add("sure_gamble");
    }
    for name in ["fast_track", "high_profile_target", "biotic_labor"] {
        t.add(name);
    }
    t.top("breaking_news");
    t.top("project_beale");
    t.own = pool(&[
        ("hedge_fund", 8),
        ("astroscript_pilot_program", 1),
        ("fast_track", 1),
        ("high_profile_target", 1),
        ("biotic_labor", 1),
        ("breaking_news", 1),
        ("project_beale", 1),
    ]);
    let picks = turn(&mut t);
    assert_eq!(
        picks[0].search.as_ref().unwrap().title,
        print("breaking_news")
    );
    assert_eq!(t.game.winner, Some(Corp));
}

#[test]
fn preserve_an_unneeded_search_when_hq_already_contains_the_finish() {
    let (mut t, atlas) = tagged(1);
    t.add("high_profile_target");
    t.add("big_brother");
    t.top("big_brother");
    t.own = pool(&[
        ("hedge_fund", 8),
        ("project_atlas", 1),
        ("high_profile_target", 1),
        ("big_brother", 2),
    ]);
    turn(&mut t);
    assert_eq!(t.game.winner, Some(Corp));
    assert_eq!(t.piece(atlas).agenda, 1);
}
