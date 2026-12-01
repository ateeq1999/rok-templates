//! The API on a real socket for [`crate::Api`]: actix-web's server.

use actix_web::HttpServer;
use tokio::net::TcpListener;
use tokio::sync::oneshot;
use tokio::task::JoinHandle;

use actix_api::app::{AppState, app};

/// Serves `state` on `listener` until `stopped` fires; the task ends once
/// the server has drained.
pub(crate) fn serve(
    listener: TcpListener,
    state: AppState,
    stopped: oneshot::Receiver<()>,
) -> std::io::Result<JoinHandle<std::io::Result<()>>> {
    let server = HttpServer::new(move || app(state.clone()))
        .workers(1)
        .disable_signals()
        .listen(listener.into_std()?)?
        .run();
    let handle = server.handle();
    tokio::spawn(async move {
        let _ = stopped.await;
        handle.stop(true).await;
    });
    Ok(tokio::spawn(server))
}
