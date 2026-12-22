use std::path::Path;
use tokio_postgres::{Client, Config, NoTls};

async fn connect(config: &Config) -> Client {
    let (db, connection) = config.connect(NoTls).await.unwrap();
    tokio::spawn(async move { connection.await.unwrap() });
    db
}

// Use only the private socket, independent of DATABASE_URL. An assertion
// failure in the exercise task still leaves cleanup to the parent task.
pub(super) async fn isolated<F>(test: impl FnOnce(Client) -> F + Send + 'static)
where
    F: Future<Output = ()> + Send + 'static,
{
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../.postgres")
        .canonicalize()
        .unwrap();
    let mut config = Config::new();
    config
        .host_path(path)
        .port(55431)
        .user("nr_game")
        .dbname("netrunner");
    let db = connect(&config).await;
    let mut random = [0; 16];
    getrandom::fill(&mut random).unwrap();
    let schema = format!("nr_test_{:032x}", u128::from_le_bytes(random));
    db.batch_execute(&format!("CREATE SCHEMA {schema}"))
        .await
        .unwrap();
    config.options(format!("-csearch_path={schema}"));
    let mut isolated = connect(&config).await;
    let result = tokio::spawn(async move {
        trace7_database::native::initialize_test(&mut isolated)
            .await
            .unwrap();
        test(isolated).await;
    })
    .await;
    db.batch_execute(&format!("DROP SCHEMA {schema} CASCADE"))
        .await
        .unwrap();
    result.unwrap();
}
