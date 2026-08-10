use crate::state::DaemonState;
use futures_util::{SinkExt, StreamExt};
use runlens_core::protocol::{self, IpcMessage, JsonRpcError};
use std::sync::Arc;
use tokio::net::TcpListener;
use tokio::sync::{broadcast, Notify, RwLock};
use tokio_tungstenite::accept_async;
use tokio_tungstenite::tungstenite::Message;
use tracing::{info, warn};

pub async fn serve(port: u16, state: Arc<RwLock<DaemonState>>, shutdown: Arc<Notify>) -> anyhow::Result<()> {
    let addr = format!("127.0.0.1:{port}");
    let listener = TcpListener::bind(&addr).await?;
    serve_listener(listener, state, shutdown).await
}

pub async fn bind(port: u16) -> anyhow::Result<TcpListener> {
    Ok(TcpListener::bind(format!("127.0.0.1:{port}")).await?)
}

pub async fn serve_listener(
    listener: TcpListener,
    state: Arc<RwLock<DaemonState>>,
    shutdown: Arc<Notify>,
) -> anyhow::Result<()> {
    let addr = listener.local_addr()?;
    info!(addr = %addr, "daemon ws listening");

    loop {
        tokio::select! {
            biased;
            _ = shutdown.notified() => {
                info!("ws server shutting down");
                break;
            }
            accepted = listener.accept() => {
                let (stream, peer) = match accepted {
                    Ok(s) => s,
                    Err(e) => {
                        warn!("ws accept error: {e}");
                        continue;
                    }
                };
                let state = state.clone();
                tokio::spawn(async move {
                    if let Err(e) = handle_connection(stream, state).await {
                        warn!("ws connection from {peer}: {e}");
                    }
                });
            }
        }
    }
    Ok(())
}

async fn handle_connection(
    stream: tokio::net::TcpStream,
    state: Arc<RwLock<DaemonState>>,
) -> Result<(), anyhow::Error> {
    let ws_stream = accept_async(stream).await?;
    let (mut ws_sender, mut ws_receiver) = ws_stream.split();

    let subscriptions = state.read().await.subscriptions.clone();
    let (_sub_id, mut sub_rx) = subscriptions.subscribe(None).await;

    loop {
        tokio::select! {
            ws_msg = ws_receiver.next() => {
                match ws_msg {
                    Some(Ok(Message::Text(text))) => {
                        match handle_message(&text, &state).await {
                            Ok(Some(response)) => {
                                let text = serde_json::to_string(&response)?;
                                if ws_sender.send(Message::Text(text.into())).await.is_err() {
                                    break;
                                }
                            }
                            Ok(None) => {}
                            Err(e) => warn!("ws message error: {e}"),
                        }
                    }
                    Some(Ok(Message::Close(_))) | None => break,
                    Some(Ok(Message::Ping(payload))) => {
                        let _ = ws_sender.send(Message::Pong(payload)).await;
                    }
                    Some(Ok(Message::Pong(_))) => {}
                    Some(Ok(Message::Binary(_))) => {}
                    Some(Ok(Message::Frame(_))) => {}
                    Some(Err(e)) => {
                        warn!("ws protocol error: {e}");
                        break;
                    }
                }
            }
            event = sub_rx.recv() => {
                match event {
                    Ok(ev) => {
                        let notification = serde_json::json!({
                            "jsonrpc": "2.0",
                            "method": "event.ingested",
                            "params": ev,
                        });
                        let text = serde_json::to_string(&notification)?;
                        if ws_sender.send(Message::Text(text)).await.is_err() {
                            break;
                        }
                    }
                    Err(broadcast::error::RecvError::Lagged(n)) => {
                        warn!("ws sub lagged by {n}");
                        continue;
                    }
                    Err(broadcast::error::RecvError::Closed) => break,
                }
            }
        }
    }

    Ok(())
}

async fn handle_message(
    text: &str,
    state: &Arc<RwLock<DaemonState>>,
) -> Result<Option<serde_json::Value>, JsonRpcError> {
    let msg = IpcMessage::parse(text.as_bytes())?;
    match msg {
        IpcMessage::Notification(notif) => {
            if let Err(e) = crate::ipc::handle_method(&notif.method, notif.params, state).await {
                warn!("ws notification error: {e}");
            }
            Ok(None)
        },
        IpcMessage::Request(req) => {
            let id = match req.id {
                runlens_core::protocol::JsonRpcId::Num(n) => serde_json::json!(n),
                runlens_core::protocol::JsonRpcId::Str(s) => serde_json::json!(s),
                runlens_core::protocol::JsonRpcId::Null => serde_json::Value::Null,
            };
            let response = match crate::ipc::handle_method(&req.method, req.params, state).await {
                Ok(result) => serde_json::json!({
                    "jsonrpc": protocol::JSON_RPC_VERSION,
                    "id": id,
                    "result": result,
                }),
                Err(err) => serde_json::json!({
                    "jsonrpc": protocol::JSON_RPC_VERSION,
                    "id": id,
                    "error": {
                        "code": err.code,
                        "message": err.message,
                    },
                }),
            };
            Ok(Some(response))
        },
    }
}
