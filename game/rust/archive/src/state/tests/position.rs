//! The transition reader still verifies the original writer's ordering and
//! escaped JSON bytes. Native positions have their own binary integrity tests.
use super::*;

#[test]
fn multilingual_shared_state_preserves_writer_bytes_across_optional_fields() {
    let state = node(
        r#"{"\uE000":"雪😀","𐀀":"𐀀","escape":"\t\"\\\u0001","numbers":[0,-0,1e21,1e-7,null]}"#,
    );
    let oracle = r#"{"escape":"\t\"\\\u0001","numbers":[0,0,1e+21,1e-7,null],"𐀀":"𐀀","":"雪😀"}"#;
    let keys = node(r#"{"__proto__":1,"10":2,"2":3,"01":4,"4294967294":5,"4294967295":6,"":7}"#);
    let ordered = r#"{"2":3,"10":2,"4294967294":5,"":7,"01":4,"4294967295":6,"__proto__":1}"#;
    let caption = "é".repeat(150_000);
    let mut bytes = Vec::new();
    let budget = Cell::new(65_536);
    for rev in 0..4 {
        let mut fields = vec![
            ("rev".into(), Node::Int(rev)),
            ("state".into(), state.clone()),
        ];
        let prefix = match rev {
            1 => String::new(),
            2 => {
                fields.push(("caption".into(), Node::from(caption.as_str())));
                format!(r#""caption":"{caption}","#)
            }
            _ => {
                fields.push(("keys".into(), keys.clone()));
                format!(r#""keys":{ordered},"#)
            }
        };
        let expected = format!(r#"{{{prefix}"rev":{rev},"state":{oracle}}}"#);
        bytes.clear();
        Node::object(fields).canonical(&mut bytes, &budget);
        assert_eq!(bytes, expected.as_bytes());
        assert_eq!(
            std::str::from_utf8(&bytes).unwrap().encode_utf16().count(),
            expected.encode_utf16().count()
        );
    }
    // The native decoder rejects an unpaired surrogate instead of hashing a
    // lossy replacement that would describe different text.
    assert!(serde_json::from_str::<Node>(r#""\ud800""#).is_err());
}

#[test]
fn a_reused_card_rehashes_changes_to_either_its_visibility_or_its_print() {
    let initial = node(r#"{"rev":0,"state":{"hand":[{"id":{"$v":[5,"project_atlas"]}}]}}"#);
    let original = encoded(&initial);
    let visible = apply(
        Some(&initial),
        &node(r#"{"rev":[1],"state":{"hand":{"0":{"id":{"$v":{"0":[7]}}}}}}"#),
    )
    .unwrap();
    let visible_bytes = encoded(&visible);
    assert_eq!(
        visible_bytes,
        r#"{"rev":1,"state":{"hand":[{"id":{"$v":[7,"project_atlas"]}}]}}"#
    );
    let moved = apply(
        Some(&visible),
        &node(r#"{"rev":[2],"state":{"hand":{"0":{"id":{"$v":{"0":[5],"1":["hedge_fund"]}}}}}}"#),
    )
    .unwrap();
    assert_eq!(
        encoded(&moved),
        r#"{"rev":2,"state":{"hand":[{"id":{"$v":[5,"hedge_fund"]}}]}}"#
    );
    assert_eq!(encoded(&visible), visible_bytes);
    assert_eq!(encoded(&initial), original);
}
