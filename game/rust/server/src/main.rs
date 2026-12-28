//! Trace Seven HTTP and WebSocket server. Run in the game directory.
#[cfg(test)]
#[macro_use]
#[path = "../../rulings.rs"]
mod rulings;
mod activity;
mod app;
mod diagnostic;
mod http;
mod native;
mod ws;

use crate::app::Application;
use crate::http::{Router, empty};
use crate::ws::Sockets;
use hyper::{server::conn::http1, service::service_fn};
use hyper_util::rt::{TokioIo, TokioTimer};
use std::{
    convert::Infallible,
    env, io,
    path::Path,
    process::ExitCode,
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

fn main() -> ExitCode {
    diagnostic::install();
    run()
}

#[tokio::main(flavor = "multi_thread", worker_threads = 2)]
async fn run() -> ExitCode {
    if let Some(status) = native::puzzle_cli().await {
        return status;
    }
    match serve().await {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            diagnostic::fatal(&error);
            ExitCode::FAILURE
        }
    }
}

async fn serve() -> io::Result<()> {
    if native::check_saves_cli().await {
        return Ok(());
    }
    // Calling the tracked constructor directly preserves the operator's
    // source location even with stripped standard-library symbols.
    let network = match Network::from_env() {
        Ok(network) => network,
        Err(hint) => return Err(diagnostic::configuration(hint)),
    };
    if native::archive_cli(network.public()).await? {
        return Ok(());
    }
    if env::args_os().nth(1).is_some() {
        return Err(diagnostic::configuration(
            "Expected --check-saves, --check-archives or a puzzle command.",
        ));
    }
    let port = env::var("PORT")
        .ok()
        .filter(|s| !s.is_empty())
        .map_or(Ok(4310), |s| s.parse::<u16>())
        .map_err(|_| diagnostic::configuration("PORT must be a valid port number."))?;
    let assets = Assets::load(Path::new(".")).map_err(|_| {
        diagnostic::configuration(
            "Could not load game assets. Verify the client build and media configuration.",
        )
    })?;
    let sockets = Arc::new(Sockets::new(network.public()));
    let listener = TcpListener::bind((network.host(), port)).await?;
    let local = listener.local_addr()?;
    let mut application = Application::start(sockets.clone(), network.public_origins());
    let router = Arc::new(Router::new(
        application.app.clone(),
        assets,
        sockets.clone(),
        network,
        local.port(),
    ));
    let signal = interrupted();
    tokio::pin!(signal);
    tokio::select! {
        status = &mut application.ready => {
            if status.is_err() {
                application.task.await??;
                return Err(diagnostic::configuration("Game service failed to start"));
            }
        }
        result = &mut signal => return result,
    }
    #[cfg(feature = "native-metrics")]
    let telemetry = application.app.telemetry.as_ref().map(|m| m.start());
    println!("Netrunner • http://{local}");

    let mut clients = JoinSet::new();
    let (stop, stopping) = watch::channel(false);
    loop {
        tokio::select! {
            result = &mut signal => { result?; break; }
            result = &mut application.task => {
                result??;
                return Err(diagnostic::configuration("Game service stopped unexpectedly"));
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
    let _ = stop.send(true);
    timeout(Duration::from_secs(6), async {
        // An HTTP request can already be reading a profile upload without
        // having queued its account job yet. Let those requests finish while
        // the WebSockets establish their cutoffs. Upgraded streams have left
        // the HTTP task set. Reserve time for queued work even on a slow upload.
        let http = async { while clients.join_next().await.is_some() {} };
        let _ = tokio::join!(sockets.drain(), timeout(Duration::from_secs(4), http));
        application.app.stop().await;
        // Complete accepted commands before closing any remaining peers
        // and releasing PostgreSQL session locks.
        application.task.await??;
        finish_connections(
            &sockets,
            clients,
            #[cfg(feature = "native-metrics")]
            telemetry,
        )
        .await;
        Ok::<_, io::Error>(())
    })
    .await??;
    Ok(())
}

// The dispatcher can finish before a peer completes its close handshake.
// Keep the exporter alive for the last socket and HTTP observations, within
// the same shutdown deadline as the connections themselves.
async fn finish_connections(
    sockets: &Sockets,
    mut clients: JoinSet<()>,
    #[cfg(feature = "native-metrics")] telemetry: Option<native::metrics::Worker>,
) {
    sockets.shutdown().await;
    while clients.join_next().await.is_some() {}
    #[cfg(feature = "native-metrics")]
    if let Some(worker) = telemetry {
        worker.stop().await;
    }
}
