//! Trace Seven HTTP and WebSocket server. Run in the game directory.
mod activity;
mod bridge;
mod http;
#[cfg(feature = "native")]
mod native;
mod ws;

use crate::bridge::Worker;
use crate::http::{Router, empty};
use crate::ws::Sockets;
use hyper::{server::conn::http1, service::service_fn};
use hyper_util::rt::{TokioIo, TokioTimer};
use std::{
    convert::Infallible,
    env, io,
    path::Path,
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    },
    time::Duration,
};
use tokio::{net::TcpListener, sync::watch, task::JoinSet, time::timeout};
use trace7_assets::Assets;
use trace7_network::Network;

async fn interrupted() -> io::Result<()> {
    #[cfg(unix)]
    {
        use tokio::signal::unix::{SignalKind, signal};
        let mut term = signal(SignalKind::terminate())?;
        tokio::select! {
            _ = term.recv() => Ok(()),
            status = tokio::signal::ctrl_c() => status,
        }
    }
    #[cfg(not(unix))]
    tokio::signal::ctrl_c().await
}

#[tokio::main(flavor = "multi_thread", worker_threads = 2)]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let network = Network::from_env()?;
    #[cfg(feature = "native")]
    if native::import_cli(network.public()).await? {
        return Ok(());
    }
    let port = env::var("PORT")
        .ok()
        .filter(|s| !s.is_empty())
        .map_or(Ok(4310), |s| s.parse::<u16>())?;
    let assets = Assets::load(Path::new("."))?;
    let sockets = Arc::new(Sockets::new(network.public()));
    let listener = TcpListener::bind((network.host(), port)).await?;
    let local = listener.local_addr()?;
    let mut worker = Worker::start(sockets.clone(), network.public_origins())?;
    let router = Arc::new(Router::new(
        worker.app.clone(),
        assets,
        sockets.clone(),
        network,
        local.port(),
    ));
    let signal = interrupted();
    tokio::pin!(signal);
    tokio::select! {
        status = &mut worker.ready => {
            if status.is_err() {
                worker.task.await??;
                return Err("Game worker failed to start".into());
            }
        }
        result = &mut signal => return Ok(result?),
    }
    println!("Netrunner • http://{local}");

    let mut clients = JoinSet::new();
    let (stop, stopping) = watch::channel(false);
    loop {
        tokio::select! {
            result = &mut signal => { result?; break; }
            result = &mut worker.task => {
                result??;
                return Err("Game worker stopped unexpectedly".into());
            }
            Some(_) = clients.join_next() => {}
            accepted = listener.accept() => {
                let (stream, address) = accepted?;
                stream.set_nodelay(true)?;
                let router = router.clone();
                let mut stopping = stopping.clone();
                clients.spawn(async move {
                    let requests = AtomicUsize::new(0);
                    let service = service_fn(move |req| {
                        let router = router.clone();
                        let last = requests.fetch_add(1, Ordering::Relaxed) >= 499;
                        async move { Ok::<_, Infallible>(router.serve(req, address.ip(), last).await) }
                    });
                    let (stream, idle) = activity::Activity::track(stream);
                    let conn = http1::Builder::new()
                        .timer(TokioTimer::new())
                        .header_read_timeout(Duration::from_secs(10))
                        .max_buf_size(8192)
                        .serve_connection(TokioIo::new(stream), service)
                        .with_upgrades();
                    tokio::pin!(conn);
                    tokio::select! {
                        _ = &mut conn => {}
                        _ = idle => {}
                        _ = stopping.changed() => {
                            conn.as_mut().graceful_shutdown();
                            let _ = conn.await;
                        }
                    }
                });
            }
        }
    }
    drop(listener);
    sockets.stop();
    let _ = stop.send(true);
    timeout(Duration::from_secs(6), async {
        worker.app.stop().await;
        // Accepted commands complete before the worker closes the peers
        // with 1012 and releases its PostgreSQL session locks.
        worker.task.await??;
        sockets.shutdown().await;
        while clients.join_next().await.is_some() {}
        Ok::<_, io::Error>(())
    })
    .await??;
    Ok(())
}
