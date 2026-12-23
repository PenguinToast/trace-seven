use super::*;
use crate::native::{rooms::deck::opponent, testdb};

#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn an_old_profile_save_cannot_reset_solo_pace_or_claim_its_hint() {
    testdb::replicas(|mut db, node, _| async move {
        let p = node.peer("learner").await;
        let deck = opponent(&json!("starter-corp"), trace7_command::Side::Corp).unwrap();
        let key = p
            .send(
                "solo",
                json!({"level":1,"side":"corp","deck":deck,"enemy":"starter-runner"}),
            )
            .await;
        let tx = db.transaction().await.unwrap();
        let mut account = Account::read(
            &tx.query_one("SELECT * FROM accounts WHERE owner='learner'", &[])
                .await
                .unwrap(),
        )
        .unwrap();
        let args = json!({"match":key});
        let tip = json!("opponent-moves");
        assert!(claim(&tx, &account, &args, &tip).await.unwrap().is_some());
        for enabled in [false, true] {
            let (saved, _) = validate(
                &tx,
                &account.owner,
                &json!({"soloSteps":enabled}),
                None,
                false,
            )
            .await
            .unwrap();
            account.profile = encode(&saved).unwrap();
            for stale in [
                json!({}),
                json!({"soloSteps":null}),
                json!({"soloSteps":"true"}),
            ] {
                let (stored, _) =
                    validate(&tx, &account.owner, &stale, Some((&saved, None)), false)
                        .await
                        .unwrap();
                assert_eq!(stored["soloSteps"], enabled);
            }
            assert!(claim(&tx, &account, &args, &tip).await.unwrap().is_none());
            assert_eq!(account.profile, encode(&saved).unwrap());
        }
    })
    .await;
}
