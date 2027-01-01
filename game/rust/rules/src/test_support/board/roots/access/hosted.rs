//! Quest Completed can access any installed non-ice. A replacement
//! occupies the original host slot even when the host was full.
use super::*;

struct Exchange {
    board: Board,
    host: Uid,
    sakai: Uid,
    trap: Uid,
    agenda: Uid,
}

fn quest(parent: &str) -> Exchange {
    let mut b = table();
    let host = live(&mut b, parent, "new");
    let destination = format!("host/{}", b.game.uid(host));
    if parent == "worlds_plaza" {
        install(&mut b, "pad_campaign", &destination);
    }
    let sakai = install(&mut b, "toshiyuki_sakai", &destination);
    install(&mut b, "marilyn_campaign", &destination);
    edit(&mut b, sakai).advancement = 1;
    b.game.corp.deck.append(&mut b.game.corp.hand);
    let trap = hand(&mut b, "project_junebug");
    let agenda = hand(&mut b, "project_atlas");
    let event = hand(&mut b, "quest_completed");
    runner(&mut b);
    for server in ["hq", "rd", "archives"] {
        b.game.this_turn.successful.push(server.into());
    }
    let handle = b.game.uid(event);
    b.choose(|a| a["kind"] == "play" && a["card"] == handle);
    let target = b.game.uid(sakai);
    b.choose(|a| a["card"] == target);
    question(&mut b, sakai);
    assert_eq!(b.game.side, Corp);
    assert_eq!(b.game.accessed_card(), Some(sakai));
    Exchange {
        board: b,
        host,
        sakai,
        trap,
        agenda,
    }
}

fn children(b: &Board, host: Uid) -> Vec<Uid> {
    b.game
        .corp_targets()
        .filter(|p| p.host == Some(host))
        .map(|p| p.uid)
        .collect()
}

#[test]
fn sakai_replaces_only_his_own_slot_with_an_eligible_hidden_card() {
    for (parent, agendas) in [("worlds_plaza", false), ("full_immersion_recstudio", true)] {
        let Exchange {
            board: b,
            host,
            sakai,
            trap,
            agenda,
        } = quest(parent);
        let actions = b.game.actions();
        assert!(actions.contains(&Action::Select(trap)));
        assert_eq!(actions.contains(&Action::Select(agenda)), agendas);
        assert!(actions.contains(&Action::Answer(false)));
        if !agendas {
            let mut illegal = b.reopen();
            assert!(illegal.game.apply(Action::Select(agenda)).is_err());
            assert_eq!(piece(&illegal, sakai).host, Some(host));
        }
        let mut pass = b.reopen();
        decline(&mut pass, sakai);
        finish(&mut pass);
        assert_eq!(pass.accesses.len(), 1);
        assert_eq!(piece(&pass, sakai).host, Some(host));
        assert_eq!(piece(&pass, sakai).advancement, 1);
        let mut hidden = None;
        for next in [trap, agenda]
            .into_iter()
            .filter(|uid| *uid == trap || agendas)
        {
            let mut swapped = b.reopen();
            select(&mut swapped, sakai, next);
            question(&mut swapped, sakai);
            assert_eq!(swapped.game.side, Runner);
            assert!(has(&swapped.game.corp.hand, sakai));
            assert_eq!(piece(&swapped, sakai).advancement, 0);
            assert_eq!(piece(&swapped, next).host, Some(host));
            assert!(!piece(&swapped, next).rezzed);
            assert_eq!(piece(&swapped, next).advancement, 1);
            let expected: Vec<_> = children(&b, host)
                .into_iter()
                .map(|uid| if uid == sakai { next } else { uid })
                .collect();
            assert_eq!(children(&swapped, host), expected);
            assert_eq!(
                swapped.game.this_turn.installed_roots,
                [site(&swapped, host)]
            );
            let menu = swapped.game.actions();
            let frame = crate::view::view(&swapped.game, Runner, &menu);
            assert!(!frame.to_string().contains(piece(&swapped, next).id.name()));
            let observation = swapped.game.observe(Runner, &menu).unwrap();
            if let Some((before, seen)) = hidden {
                assert_eq!(frame, before);
                assert!(observation == seen);
            }
            hidden = Some((frame, observation));
            for access in [false, true] {
                let mut end = swapped.reopen();
                let grip = end.game.runner.hand.len();
                answer(&mut end, sakai, access);
                if access && next == agenda {
                    during(&mut end, |a| a["access"] == "steal");
                } else if access {
                    answer(&mut end, trap, true);
                }
                finish(&mut end);
                assert_eq!(end.accesses.len(), 1 + usize::from(access));
                assert_eq!(
                    end.game.runner.hand.len(),
                    grip - 2 * usize::from(access && next == trap)
                );
                assert_eq!(
                    has(&end.game.runner.scored, agenda),
                    access && next == agenda
                );
                assert!(installed(&end, host));
                if !access {
                    assert_eq!(children(&end, host), expected);
                }
            }
        }
    }
}

#[test]
fn an_old_hosted_swap_with_only_an_agenda_in_hq_returns_to_the_access() {
    let Exchange {
        board: mut b,
        host,
        sakai,
        trap,
        agenda,
    } = quest("worlds_plaza");
    // Earlier readers offered every agenda even on an asset-only host.
    edit(&mut b, trap).id = id("hedge_fund").unwrap();
    let mut game: crate::Game =
        serde_json::from_slice(&serde_json::to_vec(&b.game).unwrap()).unwrap();
    game.bind(&b.seed, b.game.formats.each_ref().map(String::as_str))
        .unwrap();
    b.game = game;
    assert!(!b.game.actions().contains(&Action::Select(agenda)));
    finish(&mut b);
    assert_eq!(b.accesses.len(), 1);
    assert_eq!(piece(&b, sakai).host, Some(host));
    assert!(has(&b.game.corp.hand, agenda));
}
