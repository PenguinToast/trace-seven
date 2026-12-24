//! Exercise the ordinary PostgreSQL notification path between independent
//! subscribers. The test schema, never a runtime connection, supplies channels.
use super::{Client, Config, Node, schema};
use crate::native::{KEY, cluster};
use std::{future::poll_fn, sync::Arc};
use tokio::{sync::mpsc, task::JoinSet};
use tokio_postgres::{AsyncMessage, NoTls};

/// A real LISTEN session. Tests can examine the unprocessed notifications
/// when publication order or origin filtering are the subject under test.
pub(in crate::native) async fn subscriber(
    db: &Client,
    config: &Config,
    tasks: &mut JoinSet<()>,
) -> (
    cluster::Cluster,
    mpsc::Receiver<tokio_postgres::Notification>,
) {
    let (listener, mut connection) = config.connect(NoTls).await.unwrap();
    let (tx, rx) = mpsc::channel(1024);
    tasks.spawn(async move {
        while let Some(message) = poll_fn(|cx| connection.poll_message(cx)).await {
            if let AsyncMessage::Notification(n) = message.unwrap() {
                tx.send(n).await.unwrap();
            }
        }
    });
    (cluster::Cluster::subscribe(db, listener).await.unwrap(), rx)
}

async fn node(db: &Client, config: &Config, tasks: &mut JoinSet<()>) -> Node {
    let (cluster, rx) = subscriber(db, config, tasks).await;
    let mut node = Node::new(config);
    Arc::get_mut(&mut node.0).unwrap().cluster = Some(cluster);
    let state = node.0.clone();
    tasks.spawn(async move { cluster::listen(&state, Some(rx)).await.unwrap() });
    node
}

pub(in crate::native) async fn clustered<F>(
    test: impl FnOnce(Client, Node, Node) -> F + Send + 'static,
) where
    F: Future<Output = ()> + Send + 'static,
{
    schema(move |db, config| async move {
        KEY.get_or_init(|| [47; 32]);
        let mut tasks = JoinSet::new();
        let left = node(&db, &config, &mut tasks).await;
        let right = node(&db, &config, &mut tasks).await;
        tokio::select! {
            () = async {
                test(db,left,right).await;
                // Final presence updates still need both subscriber connections.
                let jobs = super::SOCKET_JOBS.with(Arc::clone);
                super::drain_sockets(&jobs).await.unwrap();
            } => (),
            stopped = tasks.join_next() => panic!("cluster listener stopped: {stopped:?}"),
        }
        tasks.shutdown().await;
    })
    .await;
}
