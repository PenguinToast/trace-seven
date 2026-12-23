//! tests/server/frozenPositions.test.ts:55. Try the original negative probes
//! at every interruption, including intermediate questions reached only after
//! an answer. Each mutation starts from the same authenticated caller edges.
use super::*;
use crate::{
    MatchHistory,
    pieces::{Pieces, Side},
};
use base64::{Engine, engine::general_purpose::STANDARD};
use brotli_decompressor::Decompressor;
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs::File,
};

#[derive(Default, Debug, PartialEq)]
struct Trials {
    decisions: usize,
    graft: usize,
    duplicate: usize,
    missing: usize,
    source: usize,
    commitment: usize,
}

fn key(owner: Owner<'_>) -> String {
    match owner {
        Owner::Card(id) => id.to_owned(),
        Owner::Mechanic(id) => format!("@{id}"),
    }
}

struct Batch<'a> {
    trials: &'a mut Trials,
    checked: BTreeSet<String>,
}

impl Batch<'_> {
    fn inspect<'a>(
        &mut self,
        sample: usize,
        image: &'a Node,
        playable: bool,
        identity: impl Fn(&str) -> &'a str,
    ) {
        let original = Resolution::load(image).unwrap();
        let planned = image
            .get("root")
            .unwrap()
            .get("declinedDuringBreak")
            .is_some();
        let res = original.validate_owners(planned);
        assert_eq!(
            res,
            Ok(()),
            "valid sample {sample}: {:?} → {}",
            original
                .active
                .iter()
                .map(|a| key(a.owner))
                .collect::<Vec<_>>(),
            original.choice.choose
        );
        self.trials.decisions += 1;
        for (i, frame) in original.active.iter().enumerate() {
            let id = key(frame.owner);
            let reject = |candidate: &Resolution, reason: InvalidOwner| {
                assert_eq!(
                    candidate.validate_owners(planned),
                    Err(reason),
                    "sample {sample} owner {id} at {i}"
                );
            };
            let mut graft = original.clone();
            graft.active.truncate(i + 1);
            graft.requested_by = Some(frame.call);
            graft.choice.choose = "mulligan";
            graft.choice.card = None;
            graft.choice.mechanic = None;
            graft.selection = Facts(None);
            reject(&graft, InvalidOwner::Opening);
            self.trials.graft += 1;

            let mut duplicate = original.clone();
            duplicate.active.insert(i + 1, frame.clone());
            reject(&duplicate, InvalidOwner::Duplicate);
            self.trials.duplicate += 1;

            if playable {
                let mut missing = original.clone();
                missing.active.remove(i);
                reject(&missing, InvalidOwner::Caller);
                self.trials.missing += 1;
            }
            let child = original
                .active
                .get(i + 1)
                .map_or(&original.selection, |a| &a.progress);
            if frame.owner == Owner::Mechanic("trigger")
                && let Some(actor) = source(frame.control.as_ref())
                && original.subject(child) == Some(actor)
                && let other = identity(actor)
                && other != actor
            {
                let mut wrong = original.clone();
                let Some(Source::Card { piece, .. }) =
                    wrong.active[i].control.as_mut().unwrap().source.as_mut()
                else {
                    unreachable!()
                };
                *piece = other;
                reject(&wrong, InvalidOwner::Source);
                self.trials.source += 1;
            }
            if frame.owner == Owner::Mechanic("priority")
                && let Some(interrupt @ ("break" | "planned-break")) =
                    frame.progress.get("interrupt").and_then(Node::as_str)
            {
                let mut changed = frame.progress.record().unwrap().to_json();
                changed["interrupt"] = json!(if interrupt == "break" {
                    "planned-break"
                } else {
                    "break"
                });
                let changed: Node = serde_json::from_value(changed).unwrap();
                let mut wrong = original.clone();
                wrong.active[i].progress = Facts(Some(&changed));
                reject(&wrong, InvalidOwner::Commitment);
                self.trials.commitment += 1;
            }
            self.checked.insert(id);
        }
    }

    fn settlement(&mut self, sample: usize, settlement: &Value) {
        // Inline settlements have no interrupted child or playable turn.
        let image: Node = serde_json::from_value(json!({
            "schema":2,"root":{},"pieces":{},
            "resolution":{"choice":{"choose":"mulligan"},"active":[settlement["owner"]]}
        }))
        .unwrap();
        let graft = Resolution::load(&image).unwrap();
        assert_eq!(
            graft.validate_owners(false),
            Err(InvalidOwner::Opening),
            "inline sample {sample}"
        );
        self.checked.insert(key(graft.active[0].owner));
        self.trials.graft += 1;
    }

    fn archived(&mut self, sample: usize, image: &Node, playable: bool) {
        let pieces = Pieces::load(image).unwrap();
        let root = image.get("root").unwrap();
        self.inspect(sample, image, playable, |actor| {
            let side = match pieces.piece(actor).unwrap().owner {
                Side::Corp => "corp",
                Side::Runner => "runner",
            };
            root.get(side)
                .unwrap()
                .get("identity")
                .unwrap()
                .as_str()
                .unwrap()
        });
    }

    fn fork(&mut self, sample: usize, step: &Value) {
        // Only the missing intermediate questions need a reference fixture.
        // Reuse the real decoder with a local namespace of physical copies.
        let identities: Vec<_> = step["identities"]
            .as_array()
            .unwrap()
            .iter()
            .map(Value::to_string)
            .collect();
        let pieces: BTreeMap<_, _> = (0..identities.len())
            .map(|i| (i.to_string(), json!({})))
            .collect();
        let subject = |p: &Value| {
            if p.is_number() {
                json!({"subject":{"$piece":p.to_string()}})
            } else {
                json!({})
            }
        };
        let mut decision =
            json!({"choice":{"choose":step["choose"]},"selection":subject(&step["subject"])});
        let active: Vec<_> = step["stack"]
            .as_array()
            .unwrap()
            .iter()
            .map(|a| {
                let mut row = json!({"progress":subject(&a["subject"])});
                for key in ["card", "mechanic"] {
                    if let Some(name) = a.get(key) {
                        row[key] = name.clone();
                    }
                }
                if let Some(source) = a.get("source") {
                    row["control"] = json!({"source":{"$source":source.to_string()}});
                }
                if let Some(interrupt) = a.get("interrupt") {
                    row["progress"]["interrupt"] = interrupt.clone();
                }
                row
            })
            .collect();
        if !active.is_empty() {
            decision["active"] = Value::Array(active);
        }
        let mut root = json!({});
        if step["planned"] == true {
            root["declinedDuringBreak"] = json!({"$set":[]});
        }
        let image = serde_json::from_value(
            json!({"schema":2,"root":root,"pieces":pieces,"resolution":decision}),
        )
        .unwrap();
        self.inspect(sample, &image, true, |actor| {
            &identities[actor.parse::<usize>().unwrap()]
        });
    }
}

#[test]
fn reject_invalid_children_in_every_frozen_owner_batch() {
    let samples: Vec<Value> = serde_json::from_reader(Decompressor::new(
        File::open(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../tests/recovery/positions.br"
        ))
        .unwrap(),
        64 * 1024,
    ))
    .unwrap();
    let cases: Vec<Value> = serde_json::from_reader(
        File::open(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../tests/recovery/cases.json"
        ))
        .unwrap(),
    )
    .unwrap();
    let forks: Vec<Value> = serde_json::from_reader(
        File::open(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/tests/recovery/owner_forks.json"
        ))
        .unwrap(),
    )
    .unwrap();
    let mut next = forks.iter();
    assert_eq!(samples.len(), 1839);
    assert_eq!(cases.len(), samples.len());
    let mut totals = Trials::default();
    for start in (0..cases.len()).step_by(24) {
        let mut batch = Batch {
            trials: &mut totals,
            checked: BTreeSet::new(),
        };
        let mut expected = BTreeSet::new();
        for index in start..cases.len().min(start + 24) {
            let sample = &samples[index];
            let case = &cases[index];
            for id in case["expected"]
                .get("covered")
                .unwrap_or(&case["ids"])
                .as_array()
                .unwrap()
            {
                let id = id.as_str().unwrap();
                if !id.contains('/') {
                    expected.insert(id.trim_start_matches("settle:").to_string());
                }
            }
            if let Some(settled) = sample.get("settlement") {
                batch.settlement(index, settled);
                continue;
            }
            let mut history = MatchHistory::new();
            for (i, frame) in sample["frames"].as_array().unwrap().iter().enumerate() {
                let bytes = STANDARD.decode(frame.as_str().unwrap()).unwrap();
                history.push(i as i32, i as i32 - 1, &bytes).unwrap();
                if sample.get("line").is_some() {
                    batch.archived(index, history.head().unwrap().engine().unwrap(), true);
                }
            }
            if sample.get("line").is_some() {
                continue;
            }
            let paths = sample["paths"].as_array();
            batch.archived(
                index,
                history.head().unwrap().engine().unwrap(),
                paths.is_some(),
            );
            if let Some(paths) = paths
                && paths.iter().any(|p| p.as_array().unwrap().len() > 1)
            {
                let answer = next.next().unwrap();
                assert_eq!(answer["index"], index);
                let branches = answer["forks"].as_array().unwrap();
                assert_eq!(branches.len(), paths.len());
                for (path, branch) in paths.iter().zip(branches) {
                    let path = path.as_array().unwrap();
                    let branch = branch.as_array().unwrap();
                    assert_eq!(path.len(), branch.len() + 1, "path at {index}");
                    for (token, step) in path.iter().zip(branch) {
                        assert_eq!(&step["token"], token);
                        batch.fork(index, step);
                    }
                }
            }
        }
        assert_eq!(batch.checked, expected, "batch starting at sample {start}");
    }
    assert!(next.next().is_none());
    assert_eq!(
        totals,
        Trials {
            decisions: 2858,
            graft: 4288,
            duplicate: 3861,
            missing: 2908,
            source: 665,
            commitment: 15
        }
    );
}
