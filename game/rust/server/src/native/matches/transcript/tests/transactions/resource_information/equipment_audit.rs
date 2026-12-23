//! Preserve the same disclosure assertions on live and restored transcripts.
use super::*;
use trace7_rules::runner::Choice;

fn activate(t: &mut Table, print: &str) {
    let source = t
        .game
        .trusted_game()
        .rig
        .iter()
        .find(|p| p.id.name() == print)
        .unwrap()
        .uid;
    let a = t
        .game
        .menu(Runner)
        .iter()
        .find(|a| matches!(a,Action::Ability{uid,..} if *uid==source))
        .unwrap()
        .clone();
    play(t, a);
}

fn pick(t: &mut Table, print: &str) {
    let g = t.game.trusted_game();
    let target = t
        .game
        .menu(g.side)
        .iter()
        .find(|a| match a {
            Action::Select(uid) | Action::Runner(Choice::Pick(uid) | Choice::Reveal(uid)) => {
                g.piece(*uid).is_some_and(|p| p.id.name() == print)
            }
            _ => false,
        })
        .unwrap_or_else(|| panic!("missing {print}: {:?}", t.game.menu(g.side)))
        .clone();
    play(t, target);
}

// Resources:34
#[test]
fn turn_start_conceals_motivations_look_but_not_the_declined_red_dress_draw() {
    let mut t = placed(&["motivation", "woman_in_the_red_dress"], |g| {
        g.runner.deck[0].id = id("corroder").unwrap();
        g.corp.deck[1].id = id("biotic_labor").unwrap();
    });
    let (stack, rd) = {
        let g = t.game.trusted_game();
        (g.runner.deck[0].uid, g.corp.deck[1].uid)
    };
    for _ in 0..2 {
        until(&mut t, |_, menu| menu.contains(&Action::Answer(true)));
        let accept = t.game.trusted_game().side == Runner;
        play(&mut t, Action::Answer(accept));
    }
    ready(&mut t, Runner);
    let g = t.game.trusted_game();
    assert_eq!(g.runner.deck[0].uid, stack);
    assert_eq!(g.corp.deck[0].uid, rd);
    for viewer in VIEWERS {
        assert!(named(&t, viewer, "biotic_labor"), "{viewer}");
        assert_eq!(
            named(&t, viewer, "corroder"),
            matches!(viewer, "runner" | "omni"),
            "{viewer}"
        );
    }
}

// Resources:50
#[test]
fn raymond_flints_self_trash_exposes_the_selected_wall_without_rezzing_it() {
    let mut t = placed(&["raymond_flint"], |g| {
        let mut ice = g.corp.deck.pop().unwrap();
        ice.id = id("heimdall_1_0").unwrap();
        ice.installed = 1;
        g.server_mut("hq").unwrap().ice.push(ice);
    });
    ready(&mut t, Runner);
    let source = t.game.trusted_game().rig[0].uid;
    assert!(!named(&t, "runner", "heimdall_1_0"));
    activate(&mut t, "raymond_flint");
    if t.game.trusted_game().phase != Phase::Action
        && t.game
            .menu(Runner)
            .iter()
            .any(|a| matches!(a, Action::Select(_) | Action::Runner(Choice::Pick(_))))
    {
        pick(&mut t, "heimdall_1_0");
    }
    ready(&mut t, Runner);
    let g = t.game.trusted_game();
    assert!(g.runner.discard.iter().any(|p| p.uid == source));
    assert!(!g.server("hq").unwrap().ice[0].rezzed);
    assert!(named(&t, "runner", "heimdall_1_0"));
}

// Resources:400
#[test]
fn tyson_shows_the_corp_which_hardware_entered_the_grip() {
    let mut t = placed(&["tyson_observatory"], |g| {
        g.runner.deck[0].id = id("corroder").unwrap();
        g.runner.deck[1].id = id("comet").unwrap();
    });
    ready(&mut t, Runner);
    assert!(!named(&t, "corp", "comet"));
    activate(&mut t, "tyson_observatory");
    pick(&mut t, "comet");
    ready(&mut t, Runner);
    assert!(named(&t, "corp", "comet"));
    assert!(!named(&t, "corp", "corroder"));
}

// Resources:480
#[test]
fn oracle_mays_wrong_prediction_still_names_the_trashed_program_to_the_corp() {
    let mut t = placed(&["oracle_may"], |g| {
        g.runner.deck[0].id = id("corroder").unwrap();
    });
    ready(&mut t, Runner);
    assert!(!named(&t, "corp", "corroder"));
    activate(&mut t, "oracle_may");
    let event = trace7_rules::cards::selection::CARD_TYPES
        .iter()
        .position(|k| *k == trace7_rules::Kind::Event)
        .unwrap();
    play(&mut t, Action::Runner(Choice::Amount(event as i16)));
    ready(&mut t, Runner);
    assert!(named(&t, "corp", "corroder"));
}

// IdentityOptional:666
#[test]
fn public_names_reach_all_perspectives_without_a_handle_for_the_named_card() {
    let mut t = placed(&[], |g| {
        g.corp.identity.id = id("azmari_edtech_shaping_the_future").unwrap();
        g.corp.hand[0].id = id("targeted_marketing").unwrap();
    });
    ready(&mut t, Corp);
    let g = t.game.trusted_game();
    let current = g.corp.hand[0].uid;
    let assignee = g.corp.identity.uid;
    let hidden = g.uid(g.runner.hand[0].uid);
    let op = t
        .game
        .menu(Corp)
        .iter()
        .find(|a| matches!(a,Action::Play{uid,..} if *uid==current))
        .unwrap()
        .clone();
    play(&mut t, op);
    play(&mut t, Action::Name(id("sure_gamble").unwrap()));
    let kind = Action::CorpChoice(trace7_rules::corp_extra::orders::Choice::Type(
        trace7_rules::Kind::Event,
    ));
    until(&mut t, |_, menu| menu.contains(&kind));
    play(&mut t, kind);
    let g = t.game.trusted_game();
    let frame = t.frames.last().unwrap();
    for viewer in VIEWERS {
        let board = frame.view(viewer);
        let choices = board["choices"].as_array().unwrap();
        let selection = |uid| {
            choices
                .iter()
                .find(|row| row["source"] == g.uid(uid))
                .unwrap()
        };
        assert_eq!(
            selection(assignee)["valueMessage"]["key"],
            "Event",
            "{viewer}"
        );
        let advert = selection(current);
        assert_eq!(
            advert["valueMessage"]["args"]["0"], "Sure Gamble",
            "{viewer}"
        );
        assert!(advert.get("card").is_none());
        assert!(!advert.to_string().contains(&hidden));
    }
}
