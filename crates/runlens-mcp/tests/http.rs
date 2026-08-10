use axum::body::Body;
use axum::http::{Request, StatusCode};
use runlens_storage::Repository;
use tower::ServiceExt;

async fn post_rpc(body: &'static str) -> serde_json::Value {
    let repo = Repository::in_memory().expect("in-memory store");
    let response = runlens_mcp::http::router(repo)
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/mcp")
                .header("content-type", "application/json")
                .body(Body::from(body))
                .expect("request"),
        )
        .await
        .expect("router response");

    assert_eq!(response.status(), StatusCode::OK);
    let bytes = axum::body::to_bytes(response.into_body(), 64 * 1024)
        .await
        .expect("body");
    serde_json::from_slice(&bytes).expect("json body")
}

#[tokio::test]
async fn http_endpoint_answers_initialize() {
    let body = post_rpc(r#"{"jsonrpc":"2.0","id":1,"method":"initialize"}"#).await;

    assert_eq!(body["jsonrpc"], "2.0");
    assert_eq!(body["result"]["serverInfo"]["name"], "runlens");
}

#[tokio::test]
async fn http_endpoint_lists_tools() {
    let body = post_rpc(r#"{"jsonrpc":"2.0","id":2,"method":"tools/list"}"#).await;

    let tools = body["result"]["tools"]
        .as_array()
        .expect("tools/list must return an array");
    assert!(
        !tools.is_empty(),
        "loopback http advertises tools, so the list must not be empty"
    );
}

#[tokio::test]
async fn http_unknown_method_returns_json_rpc_error() {
    let body = post_rpc(r#"{"jsonrpc":"2.0","id":"missing","method":"nope"}"#).await;

    assert_eq!(body["id"], "missing");
    assert_eq!(body["error"]["code"], -32601);
    assert!(body["result"].is_null());
}

#[tokio::test]
async fn http_invalid_tool_params_returns_json_rpc_error() {
    let body = post_rpc(r#"{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{}}"#).await;

    assert_eq!(body["id"], 3);
    assert_eq!(body["error"]["code"], -32602);
    assert!(body["result"].is_null());
}
