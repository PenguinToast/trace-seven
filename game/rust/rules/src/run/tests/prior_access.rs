use super::*;
use crate::view::view;
use serde_json::json;

fn multi_access(credits: i16, extra: u16) -> Game {
    let mut g = table();
    g.runner.credits = credits;
    for p in &mut g.corp.deck[..2] {
        p.id = id("bellona").unwrap();
    }
    g.central_extra_access = extra;
    g.apply(Action::Run("rd".into())).unwrap();
    pass(&mut g, Window::Access);
    g
}

#[test]
fn a_stolen_agenda_retains_the_original_access_audience_during_its_reaction() {
    for server in ["hq", "rd"] {
        let mut g = table();
        let target = install(&mut g, "diviner");
        g.piece_mut(target).unwrap().rezzed = false;
        let print = id("send_a_message").unwrap();
        g.corp.deck[0].id = print;
        for card in &mut g.corp.hand {
            card.id = print;
        }
        g.apply(Action::Run(server.into())).unwrap();
        pass(&mut g, Window::Access);
        g.apply(Encounter(Choice::Steal)).unwrap();
        let g = restore(&g);
        assert_eq!(g.side, Corp);
        assert!(g.actions().contains(&Action::Select(target)));
        let access = json!({"id":"send_a_message","from":server,"index":1,"total":1});
        assert_eq!(view(&g, Runner, &[])["accessing"], access);
        let corp = view(&g, Corp, &g.actions());
        if server == "hq" {
            assert_eq!(corp["accessing"], access);
        } else {
            assert!(corp.get("accessing").is_none());
        }
    }
}

#[test]
fn declining_the_first_copy_does_not_buy_or_expose_the_second_on_resume() {
    let mut g = multi_access(6, 1);
    let first = g.corp.deck[0].uid;
    let second = g.corp.deck[1].uid;
    assert!(view(&g, Runner, &g.actions()).get("priorAccess").is_none());
    g.apply(Encounter(Choice::Leave)).unwrap();
    let mut g = restore(&g);
    assert_eq!(g.accessed_card(), Some(second));
    let runner = view(&g, Runner, &g.actions());
    assert_eq!(
        runner["priorAccess"],
        json!({"id":"bellona","index":1,
            "summaryMessage":{"key":"Left in R&D"}})
    );
    assert!(view(&g, Corp, &[]).get("priorAccess").is_none());
    let steal = runner["actions"]
        .as_array()
        .unwrap()
        .iter()
        .find(|a| a["access"] == "steal")
        .unwrap();
    assert_eq!(steal["poolAfter"], 1);
    g.apply(Encounter(Choice::Steal)).unwrap();
    assert_eq!(g.runner.credits, 1);
    assert_eq!(g.runner.scored[0].uid, second);
    assert_eq!(g.corp.deck[0].uid, first);
    assert!(view(&g, Runner, &g.actions()).get("priorAccess").is_none());
}

#[test]
fn original_prices_and_shortfalls_survive_later_changes_to_the_pool() {
    let mut g = multi_access(6, 2);
    g.apply(Encounter(Choice::Steal)).unwrap();
    assert_eq!(
        view(&g, Runner, &g.actions())["priorAccess"]["summaryMessage"],
        json!({"key":"@join","args":{"separator":" · ",
            "0":{"key":"Stolen"},"1":{"key":"paid {0}₡","args":{"0":5}}
        }})
    );
    assert!(!g.actions().contains(&Encounter(Choice::Steal)));
    g.apply(Encounter(Choice::Leave)).unwrap();
    g.runner.credits += 10;
    let g = restore(&g);
    let runner = view(&g, Runner, &g.actions());
    assert_eq!(runner["priorAccess"]["index"], 2);
    assert_eq!(
        runner["priorAccess"]["summaryMessage"],
        json!({"key":"Can’t steal · need {0}₡ · {1}₡ available.","args":{"0":5,"1":1}})
    );
}

#[test]
fn an_order_prompt_remembers_the_root_before_returning_to_hq() {
    let mut g = table();
    let first = install(&mut g, "manegarm_skunkworks");
    install(&mut g, "manegarm_skunkworks");
    for p in &mut g.server_mut("hq").unwrap().root {
        p.rezzed = false;
    }
    g.apply(Action::Run("hq".into())).unwrap();
    pass(&mut g, Window::SelectAccess);
    g.apply(Encounter(Choice::Root(first))).unwrap();
    g.apply(Encounter(Choice::Leave)).unwrap();
    let g = restore(&g);
    assert_eq!(active(&g).unwrap().phase, Window::SelectAccess);
    let runner = view(&g, Runner, &g.actions());
    assert_eq!(
        runner["priorAccess"]["summaryMessage"]["key"],
        "Left in {0} root"
    );
    assert_eq!(
        runner["priorAccess"]["summaryMessage"]["args"]["0"]["key"],
        "HQ"
    );
    assert!(view(&g, Corp, &[]).get("priorAccess").is_none());
}
