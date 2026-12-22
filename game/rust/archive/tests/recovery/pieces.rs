use serde_json::json;
use std::ptr;
use trace7_archive::{
    Node,
    pieces::{Orientation, Pieces},
};

pub fn check(image: &Node, pieces: &Pieces) {
    let rows = image.get("pieces").unwrap().as_object().unwrap();
    let slots = pieces.bindings();
    assert_eq!(slots.len(), rows.len());
    assert_eq!(pieces.len(), rows.len());
    for (i, piece) in pieces.iter().enumerate() {
        let (key, raw) = &rows[i];
        assert_eq!(piece.key, key.as_ref());
        assert!(ptr::eq(pieces.get(key).unwrap(), raw));
        let [host, installation, counters] = slots[i];
        let expected = raw.get("host").and_then(Node::as_str);
        assert_eq!(pieces.host(piece).map(|p| p.key), expected);
        assert_eq!(
            if host < 0 {
                None
            } else {
                Some(rows[host as usize].0.as_ref())
            },
            expected
        );
        for (field, index) in [("marks", installation), ("counters", counters)] {
            let owner = raw.get(field).unwrap().as_str().unwrap_or(key);
            assert_eq!(rows[index as usize].0.as_ref(), owner);
            let linked = pieces.piece(owner).unwrap();
            let bag = |p| {
                if field == "marks" {
                    pieces.marks(p)
                } else {
                    pieces.counters(p)
                }
            };
            assert!(ptr::eq(bag(piece).unwrap(), bag(linked).unwrap()));
        }
    }
}

#[test]
fn old_rezzed_snapshots_share_upgraded_installations_but_not_counters() {
    // Preserve object insertion order, including a forward host link.
    let image: Node = serde_json::from_str(r#"{
        "schema":2,"pieces":{
        "z@1":{"uid":"z","host":"a","id":"hedge_fund","owner":"corp","zone":"hosted",
            "rezzed":true,"faceup":true,"installed":-1,"marks":"z","counters":{"power":1}},
        "a":{"id":"hedge_fund","owner":"corp","zone":"deck","installed":-1,
            "faceup":false,"rezzed":false,"marks":{},"counters":"z@1","newField":[{}]},
        "z":{"id":"hedge_fund","owner":"corp","zone":"discard","installed":0,
            "faceup":true,"rezzed":false,"marks":{"jeevesTurn":6,"actionRefundTurn":0,"declinePatch":3},"counters":{}}
        }}"#).unwrap();
    let pieces = Pieces::load(&image).unwrap();
    assert_eq!(pieces.bindings(), [[1, 2, 0], [-1, 1, 0], [-1, 2, 2]]);
    let snapshot = pieces.piece("z@1").unwrap();
    let live = pieces.piece("z").unwrap();
    assert_eq!(snapshot.uid, live.uid);
    assert_eq!(snapshot.orientation, Orientation::Rezzed);
    assert_eq!(live.orientation, Orientation::Faceup);
    assert_eq!(pieces.host(snapshot).unwrap().key, "a");
    let marks = pieces.marks(snapshot).unwrap();
    assert!(ptr::eq(marks, pieces.marks(live).unwrap()));
    assert_eq!(
        marks.to_json(),
        json!({"actionRefundTurn":0,"declinedTrashDiscount":3})
    );
    assert!(
        pieces
            .get("z")
            .unwrap()
            .get("marks")
            .unwrap()
            .get("jeevesTurn")
            .is_some()
    );
    assert!(!ptr::eq(
        pieces.counters(snapshot).unwrap(),
        pieces.counters(live).unwrap()
    ));
}

#[test]
fn broken_ownership_and_hidden_anchors_are_rejected() {
    let base = json!({"id":"hedge_fund","owner":"corp","zone":"hand","installed":-1,
        "rezzed":false,"faceup":false,"counters":{},"marks":{}});
    for (key, bad) in [
        ("host", json!("missing")),
        ("marks", json!("a")),
        ("counters", json!("b")),
        ("uid", json!("mismatched")),
        ("future", json!([{"fields":{"$id":4}}])),
        ("marks", json!({"$id":1})),
        ("counters", json!({"n":0.5})),
        (
            "playAction",
            json!({"kind":"score","id":"x","key":"x","uid":"a"}),
        ),
        (
            "playEntry",
            json!({"corp":0,"runner":0,"omni":0,"spectator":-1}),
        ),
    ] {
        let mut image = json!({"schema":2,"pieces":{"a":base,"b":base,"c":base}});
        image["pieces"]["b"]["counters"] = json!("c");
        image["pieces"]["a"][key] = bad;
        let image: Node = serde_json::from_value(image).unwrap();
        assert!(Pieces::load(&image).is_err(), "{key}");
    }
}
