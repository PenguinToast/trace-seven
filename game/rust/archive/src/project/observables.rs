//! Legacy visibility tables are interpreted only at the archive boundary.
//! These are wire edits from a reader's point of view. Live records store
//! no seat boards and never accept a client-supplied visibility table.
use super::*;
use serde_json::json;

const CORP: u8 = 1;
const RUNNER: u8 = 2;
const OMNI: u8 = 4;
const PUBLIC: u8 = 8;
const VIEWS: [u8; 4] = [CORP, RUNNER, OMNI, PUBLIC];

fn apply(parent: Option<&Node>, edit: Json) -> Node {
    let wire = serde_json::to_vec(&edit).unwrap();
    let edit = serde_json::from_slice(&wire).unwrap();
    let state = crate::state::apply(parent, &edit).unwrap();
    validate(&state).unwrap();
    state
}
fn open(board: Json) -> Node {
    apply(None, json!([{"facts":{"audience":15,"board":board}}]))
}

#[test]
fn a_revealed_hq_copy_shares_a_fact_without_lending_a_persistent_handle() {
    let known = json!({"id":"hedge_fund","uid":"secret-hand-uid"});
    let runner = json!({"uid":"hidden-0"});
    let public = json!({"uid":"hidden-corp-0"});
    let board = json!({
        "servers":[{"id":"remote1","ice":[{"uid":"public-ice","strength":6}]}],
        "corp":{"hand":[{"$v":[5,known,2,runner,8,public]}]}
    });
    for text in ["hedge_fund", "secret-hand-uid", "public-ice"] {
        assert_eq!(board.to_string().matches(text).count(), 1);
    }
    let opening = open(board);
    let change = json!({"facts":{"board":{"corp":{"hand":{"0":{"$v":{"0":[7],"":[2,2]}}}}}}});
    assert!(!change.to_string().contains("public-ice"));
    let reveal = apply(Some(&opening), change);
    let closed = apply(
        Some(&reveal),
        json!({
            "facts":{"audience":[7],"board":{"corp":{"hand":{"0":{"$v":{"0":[5],"":[2,2,2,runner]}}}}}}
        }),
    );
    for bit in VIEWS {
        let face = |n: &Node| owned(n, bit).unwrap()["corp"]["hand"][0].clone();
        assert_eq!(
            &face(&opening),
            match bit {
                RUNNER => &runner,
                PUBLIC => &public,
                _ => &known,
            }
        );
        assert_eq!(&face(&reveal), if bit == PUBLIC { &public } else { &known });
        if bit == PUBLIC {
            assert_eq!(owned(&closed, bit), Err(Error::MissingPerspective));
        } else {
            assert_eq!(&face(&closed), if bit == RUNNER { &runner } else { &known });
        }
    }
}

#[test]
fn a_private_rd_access_can_roll_one_window_without_shifting_the_other() {
    let lines: Vec<_> = (0..18)
        .map(|turn| json!({"kind":"run","turn":turn}))
        .collect();
    let prior = json!({"kind":"run","at":18});
    let opening = open(json!({"events":[prior],"logCount":{"$v":[6,18,9,18]},"logMessages":lines}));
    let access = json!({"kind":"run","access":{"from":"rd","id":"project_beale"},"at":19});
    let message =
        json!({"kind":"run","message":{"key":"Access {card}","args":{"card":"Project Beale"}}});
    let private = json!({"facts":{"board":{
        "events":[1,0,{"$v":[6,access]}],
        "logCount":{"$v":{"1":[19]}},
        "logMessages":{"0":{"kind":null,"turn":null,"$v":[[9,lines[0]]]},"":[18,0,{"$v":[6,message]}]}
    }}});
    assert_eq!(private.to_string().matches("project_beale").count(), 1);
    let step = apply(Some(&opening), private);
    let end = json!({"kind":"run","message":{"key":"Run ends"}});
    let close = json!({"facts":{"board":{
        "events":[2,0,{"kind":"run","at":{"$v":[6,20,9,19]}}],
        "logCount":{"$v":{"1":[20],"3":[19]}},
        "logMessages":{"1":{"kind":null,"turn":null,"$v":[[9,lines[1]]]},"":[-1,1,end]}
    }}});
    let bytes = close.to_string();
    assert_eq!(bytes.matches("Run ends").count(), 1);
    assert!(!bytes.contains("project_beale") && !bytes.contains("Project Beale"));
    for n in 10..=17 {
        assert!(!bytes.contains(&format!("\"turn\":{n}")));
    }
    let last = apply(Some(&step), close);
    for bit in VIEWS {
        let disclosed = matches!(bit, RUNNER | OMNI);
        let mut count = 18;
        let mut log = lines.clone();
        let mut events = vec![prior.clone()];
        for (i, frame) in [&opening, &step, &last].into_iter().enumerate() {
            assert_eq!(
                owned(frame, bit).unwrap(),
                json!({"events":events,"logCount":count,"logMessages":log})
            );
            if i == 0 && disclosed {
                log.remove(0);
                log.push(message.clone());
                count += 1;
                events.push(access.clone());
            } else if i == 1 {
                log.remove(0);
                log.push(end.clone());
                count += 1;
                events.push(json!({"kind":"run","at":count}));
            }
        }
    }
}

#[test]
fn a_shared_caption_retains_local_causal_links_without_leaking_hidden_titles() {
    let source = json!({"kind":"card","id":"karuna","uid":"private-copy"});
    let hidden = json!({"kind":"hidden"});
    let board = json!({"logCount":{"$v":[1,6,2,5,4,7,8,4]},"logMessages":[
        {"kind":"other","message":{"key":"Paid ability"},"cause":{"$v":[5,source,10,hidden]}},
        {"kind":"other","message":{"key":"Draw a card"},"cause":{"kind":"entry","at":{"$v":[1,5,2,4,4,6,8,3]}}}
    ]});
    for caption in ["Draw a card", "Paid ability"] {
        assert_eq!(board.to_string().matches(caption).count(), 1);
    }
    let state = open(board);
    for (bit, at) in VIEWS.into_iter().zip([5, 4, 6, 3]) {
        let view = owned(&state, bit).unwrap();
        assert_eq!(view["logCount"], at + 1);
        assert_eq!(
            view["logMessages"][1]["cause"],
            json!({"kind":"entry","at":at})
        );
        let private = matches!(bit, RUNNER | PUBLIC);
        assert_eq!(
            &view["logMessages"][0]["cause"],
            if private { &hidden } else { &source }
        );
        if private {
            assert!(
                !view.to_string().contains("private-copy") && !view.to_string().contains("karuna")
            );
        }
    }
}

#[test]
fn reject_overlapping_unauthorized_incomplete_or_embedded_visibility_directives() {
    let invalid = |board: Json| {
        let n: Node =
            serde_json::from_value(json!({"facts":{"audience":3,"board":board}})).unwrap();
        assert_eq!(validate(&n), Err(Error::Invalid));
    };
    for mask in [
        json!([3, "open", 1, "secret"]),
        json!([4, "secret"]),
        json!([2]),
        json!([]),
    ] {
        invalid(json!({"focus":{"$v":mask}}));
    }
    invalid(json!({"logMessages":[{"key":"Private","$v":[1,"secret"]}]}));
}
