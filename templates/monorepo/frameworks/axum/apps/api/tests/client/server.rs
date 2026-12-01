//! The API on a real socket for [`crate::Api`]: axum's server.

use std::sync::Arc;

use tokio::net::TcpListener;
use tokio::sync::oneshot;
use tokio::task::JoinHandle;

use axum_api::app::{AppState, serve_as};
use axum_api::config::AppRole;
use axum_api::shared::mail::MemoryMailer;

/// Serves `state` on `listener` in the `web` role until `stopped` fires;
/// the task ends once the server has drained.
pub(crate) fn serve(
    listener: TcpListener,
    state: AppState,
    stopped: oneshot::Receiver<()>,
) -> std::io::Result<JoinHandle<std::io::Result<()>>> {
    let mailer = Arc::new(MemoryMailer::default());
    Ok(tokio::spawn(serve_as(
        AppRole::Web,
        listener,
        state,
        mailer,
        async {
            let _ = stopped.await;
        },
    )))
}
