//! Equivalent binary scenarios to the engine's original structural patches.
//! The patcher operates on CBOR bytes, without interpreting map keys.
use super::{apply, encode};
use serde_json::{Value, json};

fn stored(value: &Value) -> Vec<u8> {
    let mut out = Vec::new();
    ciborium::into_writer(value, &mut out).unwrap();
    out
}

fn roundtrip(parent: &[u8], child: Value) -> Vec<u8> {
    let expected = stored(&child);
    let patch = encode(parent, &expected);
    let actual = apply(parent, &patch, expected.len()).unwrap();
    assert_eq!(actual, expected);
    assert_eq!(
        ciborium::from_reader::<Value, _>(&actual[..]).unwrap(),
        child
    );
    patch
}

// stateDelta:9
#[test]
fn two_forks_resume_the_same_suspended_psi_without_rewriting_the_deal() {
    let cards = (0..80)
        .map(|i| json!({"uid":format!("card-{i}"),"counters":{"agenda":1}}))
        .collect::<Vec<_>>();
    let deal = json!({"cards":cards,"stack":[{"op":"encounter","at":"triggers"},{"op":"psi","at":"runnerBid","corpBid":1}],"flag":true});
    let start = stored(&deal);
    let mut paid = deal.clone();
    paid["cards"][47]["counters"]["agenda"] = 0.into();
    paid["stack"][1]["at"] = "payRunner".into();
    paid["stack"]
        .as_array_mut()
        .unwrap()
        .push(json!({"op":"payment","at":"allocate"}));
    paid["flag"] = Value::Null;
    let payment = roundtrip(&start, paid.clone());
    assert!(!payment.windows(5).any(|w| w == b"card-"));
    assert_eq!(paid["cards"][46], deal["cards"][46]);
    assert_eq!(paid["stack"][0], deal["stack"][0]);
    roundtrip(&start, json!({"cards":cards,"stack":[deal["stack"][0]]}));
    assert_eq!(start, stored(&deal));
    assert!(roundtrip(&start, deal).len() <= 4);
    assert_eq!(
        apply(&start, &payment, stored(&paid).len()).unwrap(),
        stored(&paid)
    );
}

// stateDelta:33
#[test]
fn rolling_windows_with_duplicate_facts_retain_the_actual_suffix_and_shifted_deck() {
    let events = (0..256)
        .map(|offset| json!({"kind":"credit","offset":offset}))
        .collect::<Vec<_>>();
    let deck = (0..256).map(|i| format!("copy-{i}")).collect::<Vec<_>>();
    let start = stored(&json!({"events":events,"deck":deck}));
    let mut retained = events[2..].to_vec();
    retained.push(json!({"kind":"draw","offset":256}));
    let patch = roundtrip(&start, json!({"events":retained,"deck":deck[1..]}));
    assert!(patch.len() < 100, "{} bytes", patch.len());

    roundtrip(
        &stored(&json!(["pass", "pass", "pay", "pass", "pay"])),
        json!(["pass", "pay", "draw", "pass", "pay"]),
    );
    let old = stored(&json!(["draw","pass","pass",{"kind":"pay","amount":1},"install"]));
    let delta = roundtrip(
        &old,
        json!(["pass",{"amount":1,"kind":"pay"},"install","rez"]),
    );
    assert!(!delta.windows(7).any(|w| w == b"install"));
}

// stateDelta:52
#[test]
fn field_names_are_opaque_and_no_patch_can_invent_an_out_of_bounds_parent() {
    let before = json!({"constructor":1,"":[null]});
    let after = json!({"__proto__":{"secret":1},"":[null,1]});
    let delta = roundtrip(&stored(&before), after.clone());
    roundtrip(&stored(&after), before.clone());
    assert!(apply(&stored(&before), &delta, stored(&after).len() - 1).is_none());
    for malformed in [
        json!(null),
        json!(false),
        json!([1, 3]),
        json!([-2, 0]),
        json!([1.5, 0]),
        json!({"0":null}),
        json!({"2":[1]}),
        json!({"length":[9000]}),
        json!({"":[]}),
        json!({}),
        json!([{"b":2}]),
        json!({"missing":null}),
    ] {
        let payload = stored(&malformed);
        for parent in [vec![], stored(&json!(["a"])), stored(&before)] {
            assert!(apply(&parent, &payload, 8).is_none(), "{malformed}");
        }
    }
    // Binary operations must actually reference existing bytes and cannot
    // copy beyond either the parent or declared child, even by one byte.
    assert!(apply(&[], &[33], 8).is_none());
    assert!(apply(b"12345678", &[34, 1], 8).is_none());
    assert!(apply(b"12345678", &[33], 7).is_none());
}
