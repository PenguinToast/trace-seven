use super::*;
use serde_json::json;

mod author;

#[test]
fn author_clues_distinguish_a_missing_pile_from_empty_storage_and_installed_slots() {
    let mut p = json!({"title":"Current setup","rig":["off_campus_apartment"],
        "intel":[{"zone":"rig","hosts":[{"position":1}],"show":"count"}]});
    assert!(setup::check_details(&p).is_ok());
    p["rig"] = json!(["kati_jones"]);
    assert!(setup::check_details(&p).is_err());
    p["rig"] = json!([{"id":"madani","hosted":["cleaver"]}]);
    assert!(setup::check_details(&p).is_ok());
    p["intel"][0] = json!({"zone":"rig","hosts":[{"position":1}],"counter":"power"});
    assert!(setup::check_details(&p).is_err());
    p["rig"] = json!([{"id":"flame_out","hosted":["cleaver"]}]);
    assert!(setup::check_details(&p).is_ok());
}

#[test]
fn clues_name_only_selected_cards_and_preserve_only_requested_order() {
    let mut p = json!({
        "side":"runner","active":"corp","clicks":2,
        "corp":{"identity":"corp","deck":["before","visible","hidden","after"]},
        "runner":{"identity":"runner"},
        "servers":[{"id":"rd","ice":[{"id":"outer","rezzed":false},"inner"]}],
        "rig":[{"id":"host","hosted":[{"id":"first","counters":{"badPub":1,"hostedBadPub":2}},"secret"]}],
        "intel":[
            {"zone":"rd","start":2,"count":2,"show":"contents"},
            {"zone":"ice","server":"rd"},
            {"zone":"rig","hosts":[{"position":1}],"counter":"badPub"},
            {"side":"runner","resource":"clicks"},
            {"zone":"rd","start":3,"count":1,"show":"count"}
        ],
        "moves":[{"kind":"private"}],"alternatives":[{"replies":[{}]}]
    });
    let listing = listing::summary(&p).unwrap();
    let intel = &listing["intel"];
    assert_eq!(intel[0]["ids"], json!(["hidden", "visible"]));
    assert_eq!(intel[0]["ordered"], false);
    assert_eq!(intel[1]["unrezzed"], json!([true, false]));
    assert_eq!(intel[2]["hosts"], json!([{"position":1}]));
    assert_eq!(intel[2]["value"], 3);
    assert_eq!(intel[3]["value"], 0);
    assert!(intel[4].get("ids").is_none());
    for key in ["moves", "alternatives", "corp", "runner", "rig", "servers"] {
        assert!(listing.get(key).is_none());
    }
    p["intel"][2]["hosts"][0]["id"] = json!("stale");
    assert!(listing::summary(&p).is_none());
}

const ID: &str = "user-01234567-89ab-4cde-9123-456789abcdef";
async fn command(
    tx: &Transaction<'_>,
    identity: &Identity,
    op: &str,
    p: Value,
) -> Result<Value, String> {
    handle(tx, identity, op, &p).await.map(|u| u.value)
}

#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn retired_editions_keep_pinned_clues_and_revoke_discussion() {
    crate::native::testdb::isolated(exercise).await;
}

async fn exercise(mut db: tokio_postgres::Client) {
    let tx = db.transaction().await.unwrap();
    let guest = Identity::fixture("guest".into(), None, None);
    let catalog = command(&tx, &guest, "puzzles", json!({})).await.unwrap();
    assert!(catalog.as_array().is_some_and(|rows| !rows.is_empty()));
    assert!(
        catalog
            .as_array()
            .unwrap()
            .iter()
            .all(|entry| entry.get("moves").is_none() && entry.get("corp").is_none())
    );
    let author = Identity::fixture(
        "owner".into(),
        Some("Author".into()),
        Some("session".into()),
    );
    tx.batch_execute("INSERT INTO accounts(owner,username,recovery,profile) VALUES('owner','Author','stub','{}');
           INSERT INTO sessions(token,owner,expires) VALUES('session','owner',now()+interval '1 hour')").await.unwrap();
    tx.execute("INSERT INTO puzzle_drafts(id,owner,edition,definition,published,published_at,link_key)
            SELECT 'draft','owner',$1, definition || '{\"title\":\"private draft\"}'::jsonb,definition,now(),'secret'
            FROM puzzle_catalog ORDER BY ordinal LIMIT 1",&[&ID]).await.unwrap();
    let args = json!({"puzzle":ID});
    assert_eq!(
        command(&tx, &guest, "communityPuzzles", json!({}))
            .await
            .unwrap(),
        json!([])
    );
    assert!(
        command(&tx, &guest, "communityPuzzle", args.clone())
            .await
            .is_err()
    );
    let linked = command(
        &tx,
        &guest,
        "communityPuzzle",
        json!({"puzzle":ID,"puzzleKey":"secret"}),
    )
    .await
    .unwrap();
    assert_eq!(linked["public"], false);
    assert_ne!(linked["title"], "private draft");
    assert!(linked.get("moves").is_none());
    assert!(
        command(&tx, &guest, "puzzleComments", args.clone())
            .await
            .is_err()
    );
    let drafts = command(&tx, &author, "puzzleDrafts", json!({}))
        .await
        .unwrap();
    assert_eq!(drafts[0]["publication"]["key"], "secret");
    assert!(
        command(&tx, &guest, "puzzleDrafts", json!({}))
            .await
            .is_err()
    );
    tx.execute("UPDATE puzzle_drafts SET link_key=NULL", &[])
        .await
        .unwrap();
    let listed = command(&tx, &guest, "communityPuzzles", json!({}))
        .await
        .unwrap();
    assert_eq!(listed[0]["id"], ID);
    assert_eq!(listed[0]["public"], true);
    assert_eq!(
        command(&tx, &guest, "communityPuzzles", json!({"before":ID}))
            .await
            .unwrap(),
        json!([])
    );
    let post = json!({"puzzle":ID,"text":"  hello   "});
    assert!(
        command(&tx, &guest, "postPuzzleComment", post.clone())
            .await
            .is_err()
    );
    command(&tx, &author, "postPuzzleComment", post.clone())
        .await
        .unwrap();
    let comments = command(&tx, &guest, "puzzleComments", args.clone())
        .await
        .unwrap();
    let comment = &comments["comments"][0];
    assert_eq!(comment["text"], "hello");
    assert_eq!(comment["canDelete"], false);
    assert_eq!(comment["author"], true);
    assert!(comment.get("owner").is_none());
    let stats = command(&tx, &guest, "puzzleStats", json!({"puzzles":[ID]}))
        .await
        .unwrap();
    assert_eq!(stats[ID]["comments"], 1);
    command(
        &tx,
        &author,
        "deletePuzzleComment",
        json!({"puzzle":ID,"n":comment["n"]}),
    )
    .await
    .unwrap();
    command(&tx, &author, "postPuzzleComment", post.clone())
        .await
        .unwrap();
    let attempt = json!({"id":"attempt","at":9,"puzzle":ID,"revision":1,"winner":"corp",
        "seats":{"corp":{"owner":"AI"},"runner":{"owner":"guest"}}});
    tx.execute(
        "INSERT INTO native_archives(kind,id,metadata,payload)
            SELECT 'match','attempt',jsonb_build_object(
              'c','AI','r','guest','data',$1::text,
              'puzzle',jsonb_build_object('definition',published::text,'author','Author')),''
            FROM puzzle_drafts",
        &[&attempt.to_string()],
    )
    .await
    .unwrap();
    command(
        &tx,
        &author,
        "deletePuzzleDraft",
        json!({"draft":"draft","revision":1}),
    )
    .await
    .unwrap();
    assert_eq!(
        command(
            &tx,
            &guest,
            "communityPuzzle",
            json!({"puzzle":ID,"puzzleKey":false})
        )
        .await
        .unwrap(),
        linked
    );
    // Only the original solver may use a withdrawn snapshot. A stale seat
    // index, expired guest or shadowing native save cannot revive the clue.
    let outsider = Identity::fixture("stranger".into(), None, None);
    assert!(
        command(&tx, &outsider, "communityPuzzle", args.clone())
            .await
            .is_err()
    );
    for change in [
        json!({"id":"different"}),
        json!({"room":"private"}),
        json!({"guestExpiresAt":1}),
        json!({"replayExpired":true}),
        json!({"seats":{"corp":{"owner":"guest"},"runner":{"owner":"AI"}}}),
    ] {
        let mut invalid = attempt.clone();
        invalid
            .as_object_mut()
            .unwrap()
            .extend(change.as_object().unwrap().clone());
        tx.execute(
            "UPDATE native_archives SET metadata=jsonb_set(metadata,'{data}',to_jsonb($1::text))
                WHERE kind='match' AND id='attempt'",
            &[&invalid.to_string()],
        )
        .await
        .unwrap();
        assert!(
            command(&tx, &guest, "communityPuzzle", args.clone())
                .await
                .is_err(),
            "{change}"
        );
    }
    tx.execute(
        "UPDATE native_archives SET metadata=jsonb_set(metadata,'{data}',to_jsonb($1::text))
            WHERE kind='match' AND id='attempt'",
        &[&attempt.to_string()],
    )
    .await
    .unwrap();
    tx.batch_execute(
        "INSERT INTO native_matches(id,data,owners,updated)
            VALUES('attempt','{}',ARRAY['stranger'],1)",
    )
    .await
    .unwrap();
    assert!(
        command(&tx, &guest, "communityPuzzle", args.clone())
            .await
            .is_err()
    );
    assert!(command(&tx, &guest, "puzzleComments", args).await.is_err());
    assert!(
        command(&tx, &author, "postPuzzleComment", post)
            .await
            .is_err()
    );
    assert_eq!(
        command(&tx, &guest, "puzzleStats", json!({"puzzles":[ID]}))
            .await
            .unwrap(),
        json!({})
    );
}

fn sample() -> Value {
    json!({
        "id":"draft-12-345","side":"corp","clicks":1,"turns":1,"title":"Sample","difficulty":1,
        "art":"offworld_office","target":{"kind":"score","card":"offworld_office","server":"remote1"},
        "corp":{"identity":"haas_bioroid_precision_design","credits":5,"hand":["hedge_fund"]},
        "runner":{"identity":"barry_baz_wong_tri_maf_veteran","credits":5,"deck":["unity","endurance"]},
        "rig":["cleaver","unity"],
        "servers":[{"id":"hq","ice":["kessleroid"]},{"id":"remote1","ice":["maskirovka"],
            "root":[{"id":"offworld_office","counters":{"advancement":3}}]}],
        "intel":[{"zone":"ice","server":"hq"},{"side":"runner","resource":"credits"}],
        "flags":{"success:hq":1},"timing":{"runner":{"stops":{"payment":"always"}}},
        "hints":["",""],"insight":"","moves":[]
    })
}

fn author_sample() -> Value {
    let mut p = sample();
    p["flags"] = json!({});
    p["runner"]["identity"] = json!("the_catalyst_convention_breaker");
    p["corp"]["identity"] = json!("the_syndicate_profit_over_principle");
    p
}

#[test]
fn author_starts_an_empty_line_at_current_timing_without_inventing_a_pool() {
    let mut request = json!({"puzzle":author_sample()});
    let empty = drafts::author_input(&request).unwrap();
    assert_eq!(empty["solutionVersion"], drafts::TIMING);
    assert!(empty.get("solutionPool").is_none());
    request["puzzle"]["moves"] = json!([{"kind":"credit","actor":"corp"}]);
    let old = drafts::author_input(&request).unwrap();
    assert!(old.get("solutionVersion").is_none());
    assert!(old.get("solutionPool").is_none());
    for edition in [11, drafts::TIMING] {
        request["puzzle"]["solutionVersion"] = edition.into();
        let mut line = drafts::author_input(&request).unwrap();
        drafts::migrate(&mut line);
        assert_eq!(line["solutionVersion"], edition);
        assert!(line.get("solutionPool").is_none());
    }
    request["puzzle"]["solutionVersion"] = (drafts::TIMING + 1).into();
    assert!(drafts::author_input(&request).is_err());
}

#[test]
fn author_replays_an_exact_prefix_and_rejects_a_stale_or_forged_win() {
    fn record(p: &Value, key: Option<&str>) -> Value {
        let mut request = json!({"mode":"record","puzzle":p,"includeLog":true});
        if let Some(k) = key {
            request["action"] = json!({"key":k});
        }
        let pos = drafts::author_input(&request).unwrap();
        super::super::matches::author_play(&request, pos).unwrap()
    }
    fn choice<'a>(out: &'a Value, kind: &str) -> &'a str {
        out["view"]["actions"]
            .as_array()
            .unwrap()
            .iter()
            .find(|a| a["kind"] == kind)
            .unwrap_or_else(|| panic!("no {kind} in {}", out["view"]["actions"]))["key"]
            .as_str()
            .unwrap()
    }
    let mut p = author_sample();
    p["servers"] =
        json!([{"id":"remote1","root":[{"id":"offworld_office","counters":{"advancement":3}}]}]);
    p["intel"] = json!([]);
    p["rig"] = json!([]);
    p["corp"]["deck"] = json!(["hedge_fund"]);
    let start = record(&p, None);
    assert_eq!(start["validCount"], 0);
    let key = choice(&start, "advance");
    let first = record(&p, Some(key));
    assert_eq!(first["moves"][0]["kind"], "advance", "{first}");
    assert_eq!(first["states"][0]["corp"], 5);
    p["moves"] = first["moves"].clone();
    let stale = record(&p, Some(key));
    assert_eq!(stale["validCount"], 1);
    assert!(stale["error"]["key"].is_string());
    let done = record(&p, Some(choice(&first, "score")));
    assert_eq!(done["verified"], true, "{done}");
    assert_eq!(done["view"]["winner"], "corp");
    p["moves"] = done["moves"].clone();
    super::super::matches::check_scripts(&p, true).unwrap();
    p["moves"][0]["credits"] = 999.into();
    assert!(super::super::matches::check_scripts(&p, true).is_err());
    assert_eq!(record(&p, None)["verified"], false);
}

#[test]
fn an_old_recorded_install_offers_the_current_credit_split_to_either_actor() {
    for capturing in [false, true] {
        let mut p = author_sample();
        let stored = if capturing { 3 } else { 1 };
        p["active"] = json!("runner");
        p["clicks"] = json!(3);
        p["runner"]["hand"] = json!(["the_twinning"]);
        p["runner"]["credits"] = json!(6);
        p["rig"] = json!([{"id":"paladin_poemu","counters":{"credit":stored}}]);
        p["timing"] = json!({});
        p["intel"] = json!([]);
        let request = json!({"mode":"record","capture":capturing});
        let record = |p: &Value| super::super::matches::author_play(&request, p.clone()).unwrap();
        if capturing {
            let before = record(&p);
            let offer = &before["offer"];
            let install = offer["options"]
                .as_array()
                .unwrap()
                .iter()
                .find(|x| x["move"]["kind"] == "install")
                .unwrap();
            p["decisions"] = json!([{"at":offer["step"]["at"],"move":install["move"]}]);
        } else {
            p["side"] = json!("runner");
            p["target"] = json!({"kind":"points"});
            p["moves"] = json!([{"kind":"install","actor":"runner","card":{"id":"the_twinning"},"credits":3}]);
        }
        for version in [if capturing { 8 } else { 7 }, drafts::TIMING] {
            p["solutionVersion"] = json!(version);
            let result = record(&p);
            assert!(result["error"].is_null(), "{}", result["error"]);
            let board = &result["view"];
            assert_eq!(board["runner"]["credits"], 6);
            let sources = &board["funding"]["sources"];
            assert_eq!(sources[0]["suggested"], stored);
            assert_eq!(sources[1]["suggested"], 3 - stored);
            if !capturing {
                let mut line = p.clone();
                line["moves"].as_array_mut().unwrap().push(json!({
                    "kind":"pay","actor":"runner","account":"card","source":{"id":"paladin_poemu"},
                    "credits":0,"remaining":[{"account":"pool","credits":3}]
                }));
                let paid = record(&line);
                assert!(paid["error"].is_null(), "{}", paid["error"]);
                assert_eq!(paid["view"]["runner"]["credits"], 3);

                let zero = board["actions"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .find(|a| a["mode"] == 0)
                    .unwrap();
                let append = json!({"mode":"record","action":{"key":zero["key"],"plan":{
                    "fundingPlan":[{"source":"pool","amount":3},{"source":sources[0]["uid"],"amount":0}]
                }}});
                let written = super::super::matches::author_play(&append, p.clone()).unwrap();
                assert!(written["error"].is_null(), "{}", written["error"]);
                assert_eq!(
                    written["moves"][1]["remaining"],
                    line["moves"][1]["remaining"]
                );
                assert_eq!(written["view"], paid["view"]);

                for stale in [
                    json!({"account":"run","credits":3}),
                    json!({"account":"pool","credits":2}),
                ] {
                    line["moves"][1]["remaining"][0] = stale;
                    let rejected = record(&line);
                    assert!(rejected["error"].is_object());
                    assert_eq!(rejected["view"], *board);
                }
            }
        }
    }
}

#[test]
fn author_can_capture_an_opponent_reply_and_replay_only_at_the_same_moment() {
    let mut p = author_sample();
    p["active"] = json!("runner");
    p["runner"]["hand"] = json!(["sure_gamble"]);
    p["rig"] = json!([]);
    p["servers"] =
        json!([{"id":"remote1","root":[{"id":"offworld_office","counters":{"advancement":3}}]}]);
    p["intel"] = json!([]);
    p["corp"]["deck"] = json!(["hedge_fund", "hedge_fund"]);
    let request = json!({"mode":"record","capture":true});
    let capture = |p: &Value| super::super::matches::author_play(&request, p.clone()).unwrap();
    let first = capture(&p);
    let offer = &first["offer"];
    assert_eq!(offer["step"]["at"]["phase"], "action", "{first}");
    let credit = offer["options"]
        .as_array()
        .unwrap()
        .iter()
        .find(|o| o["move"]["kind"] == "credit")
        .unwrap();
    p["decisions"] = json!([{"at":offer["step"]["at"],"move":credit["move"]}]);
    let again = capture(&p);
    assert_eq!(again["steps"][0]["rule"], 0, "{again}");
    assert_eq!(again["view"]["runner"]["credits"], 6);
    p["decisions"][0]["at"]["occurrence"] = 2.into();
    assert_eq!(capture(&p)["offer"]["step"]["at"]["occurrence"], 1);
}

#[test]
fn setup_requires_typed_cards_zones_and_inventory() {
    let puzzle = sample();
    assert!(setup::valid(&puzzle));
    for (key, bad) in [
        ("rig", json!(["maskirovka"])),
        ("servers", json!([{"id":"hq","root":["offworld_office"]}])),
        ("servers", json!([{"id":"rd"},{"id":"rd"}])),
        (
            "servers",
            json!([{"id":"remote1","root":["offworld_office","offworld_office"]}]),
        ),
        (
            "timing",
            json!({"corp":{"stops":{"program-install":"always"}}}),
        ),
        ("intel", json!([{"zone":"hq","server":"rd"}])),
        ("moves", json!([{"kind":"credit"}])),
        ("turns", Value::Null),
        ("unknown", json!(true)),
    ] {
        let mut changed = puzzle.clone();
        changed[key] = bad;
        assert!(!setup::valid(&changed), "accepted {key}");
    }
    let mut excess = puzzle;
    excess["runner"]["deck"] = json!(vec!["unity"; 100]);
    excess["runner"]["hand"] = json!(vec!["cleaver"; 100]);
    assert!(!setup::valid(&excess));
}

#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn draft_ownership_revisions_and_withdrawal() {
    crate::native::testdb::isolated(drafts).await;
}

async fn drafts(mut db: tokio_postgres::Client) {
    let tx = db.transaction().await.unwrap();
    tx.batch_execute("INSERT INTO accounts(owner,username,recovery,profile)
        VALUES('author','author','stub','{}'),('other','other','stub','{}');
        INSERT INTO sessions(token,owner,expires) SELECT owner,owner,now()+interval '1 hour' FROM accounts;")
        .await.unwrap();
    let who = |name: &str| Identity::fixture(name.into(), Some(name.into()), Some(name.into()));
    let author = who("author");
    let other = who("other");
    let created = command(&tx, &author, "savePuzzleDraft", json!({"puzzle":sample()}))
        .await
        .unwrap();
    assert_eq!(created["revision"], 1);
    assert!(created.get("puzzle").is_none());
    let id = &created["id"];
    let ask = json!({"draft":id});
    assert!(
        command(&tx, &other, "puzzleDraft", ask.clone())
            .await
            .is_err()
    );
    let mut current = command(&tx, &author, "puzzleDraft", ask.clone())
        .await
        .unwrap();
    assert_eq!(current["puzzle"]["solutionVersion"], drafts::TIMING);
    assert_eq!(current["puzzle"]["solutionPool"], drafts::POOL);
    current["puzzle"]["title"] = json!("Revision");
    let update = json!({"puzzle":current["puzzle"],"draft":id,"revision":1});
    assert!(
        command(&tx, &other, "savePuzzleDraft", update.clone())
            .await
            .is_err()
    );
    let saved = command(&tx, &author, "savePuzzleDraft", update.clone())
        .await
        .unwrap();
    assert_eq!(saved["revision"], 2);
    assert!(
        command(&tx, &author, "savePuzzleDraft", update)
            .await
            .is_err()
    );
    assert!(confirmed(&tx, &author, &created).await.is_err());
    assert!(confirmed(&tx, &other, &saved).await.is_err());
    assert!(
        command(
            &tx,
            &author,
            "publishPuzzle",
            json!({"draft":id,"revision":2,"visibility":"link"})
        )
        .await
        .is_err()
    );
    // An existing linked recording must remain readable by its author
    // even if its old line cannot be audited by the native interpreter.
    tx.execute("UPDATE puzzle_drafts SET definition=definition || '{\"solutionVersion\":4,\"moves\":[{\"kind\":\"credit\"}]}'::jsonb",&[]).await.unwrap();
    tx.execute("UPDATE puzzle_drafts SET edition=$1,link_key='private',published_at=now(),published=definition",&[&ID]).await.unwrap();
    let mut pinned = command(&tx, &author, "puzzleDraft", ask.clone())
        .await
        .unwrap();
    assert_eq!(pinned["puzzle"]["solutionVersion"], 4);
    assert_eq!(pinned["publication"]["key"], "private");
    pinned["puzzle"]["title"] = json!("Renamed");
    let edited = command(
        &tx,
        &author,
        "savePuzzleDraft",
        json!({"draft":id,"revision":2,"puzzle":pinned["puzzle"]}),
    )
    .await
    .unwrap();
    assert_eq!(edited["publication"]["current"], false);
    let rev = edited["revision"].clone();
    // A current revision does not authorize replacing the puzzle identity.
    let mut replacement = sample();
    replacement["id"] = json!("draft-12-346");
    assert!(
        command(
            &tx,
            &author,
            "savePuzzleDraft",
            json!({"draft":id,"revision":rev,"puzzle":replacement})
        )
        .await
        .is_err()
    );
    let result = command(
        &tx,
        &author,
        "publishPuzzle",
        json!({"draft":id,"revision":rev,"visibility":"private"}),
    )
    .await
    .unwrap();
    assert!(result.get("publication").is_none());
    assert!(confirmed(&tx, &author, &edited).await.is_err());
    let kept = command(&tx, &author, "puzzleDraft", ask).await.unwrap();
    assert_eq!(kept["puzzle"], pinned["puzzle"]);
}

mod attempts;
mod draft_lifecycle;
mod published;
mod session;
mod social;
