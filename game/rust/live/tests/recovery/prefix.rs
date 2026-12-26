//! Local, private manual-priority reproductions. Capture on the original
//! engine once. Compare by the decision and chosen terms, never by offset.
use serde::{Deserialize, Serialize};
use std::{
    env,
    fs::{File, OpenOptions},
    io::BufReader,
};
use trace7_archive::digest;
use trace7_rules::{DecisionPoint, Deck, Game, id, run};

#[derive(Deserialize, Serialize)]
struct List {
    identity: String,
    copies: Vec<String>,
}

#[derive(Deserialize, Serialize)]
struct Deal {
    engine: String,
    seed: String,
    format: String,
    decks: [List; 2],
    choices: Vec<Choice>,
}

#[derive(Deserialize, Serialize)]
#[serde(untagged)]
enum Choice {
    Offset(usize),
    Recorded {
        scope: String,
        terms: String,
        description: String,
    },
}

fn fingerprint(value: impl Serialize) -> String {
    let mut bytes = Vec::new();
    ciborium::into_writer(&value, &mut bytes).unwrap();
    digest(&bytes)
}

fn locate(choices: impl Iterator<Item = String>, expected: &str) -> Result<usize, &'static str> {
    let mut same = choices.enumerate().filter(|(_, key)| key == expected);
    match (same.next(), same.next()) {
        (Some((i, _)), None) => Ok(i),
        (None, _) => Err("offer changed"),
        _ => Err("ambiguous offer"),
    }
}

#[test]
fn reordered_offers_are_resolved_only_by_unique_terms() {
    let find = |list: [&str; 2]| locate(list.into_iter().map(String::from), "paid");
    assert_eq!(find(["paid", "pass"]), Ok(0));
    assert_eq!(find(["pass", "paid"]), Ok(1));
    assert_eq!(find(["pass", "free"]), Err("offer changed"));
    assert_eq!(find(["paid", "paid"]), Err("ambiguous offer"));
}

#[test]
#[ignore = "operator-supplied local reproduction, see MANUAL.md"]
fn private_manual_prefix() {
    let path = env::var_os("TRACE7_PREFIX").expect("supply a private reproduction file");
    let revision = env::var("TRACE7_ENGINE_SHA").expect("supply the tested Git revision");
    let capture = env::var_os("TRACE7_CAPTURE");
    let mut input: Deal =
        serde_json::from_reader(BufReader::new(File::open(path).unwrap())).expect("manual deal");
    assert!(!input.choices.is_empty());
    for sha in [&input.engine, &revision] {
        assert!(sha.len() == 40 && sha.bytes().all(|b| b.is_ascii_hexdigit()));
    }
    if capture.is_some() {
        assert!(
            input.engine == revision,
            "capture requires the source revision"
        );
    }
    let decks = input.decks.each_ref().map(|list| Deck {
        identity: id(&list.identity).expect("identity"),
        format: input.format.clone(),
        copies: list
            .copies
            .iter()
            .map(|name| id(name).expect("print"))
            .collect(),
    });
    let mut game = Game::recorded_deal(&input.seed, decks, None).unwrap();
    run::configure(&mut game, [true; 2]);
    game.manual_funding = [true; 2];
    run::set_smart(&mut game, false, [false; 2]);
    let mut point = DecisionPoint::new(game);
    let mut failure = None;
    let total = input.choices.len();
    for (i, choice) in input.choices.iter_mut().enumerate() {
        let step = i + 1;
        let g = point.game();
        let scope = fingerprint(g.decision_scope());
        let key = |a| fingerprint(g.offer_terms(a));
        let k = match choice {
            Choice::Offset(k) if capture.is_some() => {
                let a = point.menu().get(*k).expect("original offset unavailable");
                let idx = *k;
                *choice = Choice::Recorded {
                    scope,
                    terms: key(a),
                    description: format!("{a:?}"),
                };
                idx
            }
            Choice::Recorded {
                scope: expected,
                terms,
                ..
            } if capture.is_none() => {
                assert!(*expected == scope, "decision changed at step {step}");
                locate(point.menu().iter().map(key), terms)
                    .unwrap_or_else(|e| panic!("{e} at step {step}"))
            }
            _ => panic!("supply only offsets for capture and only recorded terms for comparison"),
        };
        // Reopen just before the failing action. A comparison on a hot
        // simulation alone can miss a broken suspended instruction.
        let cold = if step == total && capture.is_none() {
            let mut restored: Game =
                serde_json::from_slice(&serde_json::to_vec(g).unwrap()).unwrap();
            restored.bind(&input.seed, [&input.format; 2]).unwrap();
            let mut cold = DecisionPoint::new(restored);
            assert!(cold.menu() == point.menu(), "menu changed after restore");
            cold.begin_revision(step.try_into().unwrap());
            Some(cold)
        } else {
            None
        };
        point.begin_revision(step.try_into().unwrap());
        match point.play(k) {
            Ok(next) => {
                if let Some(cold) = cold {
                    let resumed = cold.play(k).expect("offer failed after restore");
                    assert!(resumed.menu() == next.menu());
                    assert!(resumed.game().activity() == next.game().activity());
                    assert!(fingerprint(resumed.game()) == fingerprint(next.game()));
                }
                point = next;
            }
            Err(e) => {
                failure = Some((step, e));
                break;
            }
        }
    }
    if let Some(output) = capture {
        if let Some((n, _)) = &failure {
            input.choices.truncate(*n);
        }
        let mut options = OpenOptions::new();
        options.write(true).create_new(true);
        #[cfg(unix)]
        std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
        serde_json::to_writer(options.open(output).unwrap(), &input).unwrap();
    }
    eprintln!("engine {} -> {}", input.engine, revision);
    if let Some((step, e)) = failure {
        panic!("legal offer failed at step {step}: {e}")
    }
    eprintln!("verified {total} choices");
}
