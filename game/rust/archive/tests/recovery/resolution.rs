use serde_json::json;
use trace7_archive::{
    Node,
    resolution::{Owner, Resolution},
};

pub fn check(image: &Node, stack: &Resolution) -> bool {
    let mut attributed = false;
    let raw = image.get("resolution").unwrap();
    assert_eq!(
        raw.get("choice").unwrap().get("choose").unwrap().as_str(),
        Some(stack.choice.choose)
    );
    for (encoded, entry) in raw
        .get("active")
        .and_then(Node::as_array)
        .unwrap_or_default()
        .iter()
        .zip(&stack.active)
    {
        match entry.owner {
            Owner::Card(id) => assert_eq!(encoded.get("card").unwrap().as_str(), Some(id)),
            Owner::Mechanic(id) => {
                assert_eq!(encoded.get("mechanic").unwrap().as_str(), Some(id))
            }
        }
        attributed |= entry.control.as_ref().is_some_and(|c| c.source.is_some());
    }
    attributed
}

#[test]
fn forward_and_cross_tree_references_preserve_the_original_owner() {
    let image:Node=serde_json::from_value(json!({
        "schema":2, "root":{"shared":{"$id":2,"value":3}}, "pieces":{"a":{}},
        "resolution":{"choice":{"choose":"mulligan"}, "selection":{"$ref":1},
            "active":[{"mechanic":"opening","progress":{"$id":1,"subject":{"$piece":"a"},"quantity":2,"shared":{"$ref":2}}}]}
    })).unwrap();
    let r = Resolution::load(&image).unwrap();
    assert!(std::ptr::eq(
        r.selection.record().unwrap(),
        r.active[0].progress.record().unwrap()
    ));
    assert_eq!(r.selection.get("n").unwrap().as_i64(), Some(2));
    assert_eq!(
        r.selection
            .get("p")
            .unwrap()
            .get("$piece")
            .unwrap()
            .as_str(),
        Some("a")
    );
    assert!(std::ptr::eq(
        r.resolve(r.selection.get("shared").unwrap()).unwrap(),
        image.get("root").unwrap().get("shared").unwrap()
    ));
}

#[test]
fn invalid_ownership_and_saved_execution_controls_fail_closed() {
    for entry in [
        json!({"mechanic":"phase-analysis"}),
        json!({"mechanic":"draw","card":"card"}),
        json!({"mechanic":"draw","progress":{"$ref":1}}),
        json!({"mechanic":"draw","progress":{"$id":1,"next":{"$ref":1}}}),
        json!({"mechanic":"draw","progress":{"p":1,"subject":2}}),
        json!({"mechanic":"draw","progress":{"subject":{"$piece":"missing"}}}),
        json!({"mechanic":"draw","progress":{"nested":{"callback":"bad"}}}),
        json!({"mechanic":"draw","control":{"side":"omni"}}),
        json!({"mechanic":"draw","control":{"subroutine":{"blocksSpend":false}}}),
    ] {
        let image: Node = serde_json::from_value(json!({"schema":2,"root":{},"pieces":{},
            "resolution":{"choice":{"choose":"mulligan"},"active":[entry]}}))
        .unwrap();
        assert!(Resolution::load(&image).is_err());
    }
}
