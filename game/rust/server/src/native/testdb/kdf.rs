//! Production admits two concurrent scrypt derivations per process (128 MiB
//! each) and rejects excess requests with HTTP 429. Independent test schemas
//! still share those permits. Reserve the full budget per credential fixture
//! so both replicas can race and exercise the real admission checks.
use crate::native::testdb::{self, Node};
use tokio::sync::Mutex;
use tokio_postgres::Client;

pub(in crate::native) static FIXTURE: Mutex<()> = Mutex::const_new(());

pub(in crate::native) async fn clustered<F>(
    test: impl FnOnce(Client, Node, Node) -> F + Send + 'static,
) where
    F: Future<Output = ()> + Send + 'static,
{
    let _guard = FIXTURE.lock().await;
    testdb::clustered(test).await;
}

pub(in crate::native) async fn replicas<F>(
    test: impl FnOnce(Client, Node, Node) -> F + Send + 'static,
) where
    F: Future<Output = ()> + Send + 'static,
{
    let _guard = FIXTURE.lock().await;
    testdb::replicas(test).await;
}
