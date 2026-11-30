//! End-to-end tests for OpenAI WebSocket mode against an in-process
//! WebSocket server that speaks the Responses event protocol.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use aura_core::transport::TransportMode;
use aura_core::{OpenAIProvider, Provider};
use aura_types::{CreateResponseRequest, StreamEvent};
use futures_util::{SinkExt, StreamExt};
use serde_json::{json, Value};
use tokio::net::TcpListener;
use tokio_tungstenite::tungstenite::handshake::server::{Request, Response as HsResponse};
use tokio_tungstenite::tungstenite::Message;

#[derive(Default)]
struct ServerLog {
    connections: AtomicUsize,
    auth_headers: Mutex<Vec<String>>,
    requests: Mutex<Vec<Value>>,
}

/// Reply frames for one `response.create`, echoing the user's text.
fn reply_frames(n: usize, model: &str, text: &str) -> Vec<Value> {
    let id = format!("resp_{n}");
    let response = |status: &str, output: Value| {
        json!({"id": id, "object": "response", "model": model, "status": status,
               "created_at": 1_700_000_000, "output": output})
    };
    let message = json!({"type": "message", "id": "msg_1", "role": "assistant",
                         "status": "completed",
                         "content": [{"type": "output_text", "text": text, "annotations": []}]});
    let mut completed = response("completed", json!([message.clone()]));
    completed["usage"] = json!({"input_tokens": 12, "output_tokens": 3, "total_tokens": 15,
                                "input_tokens_details": {"cached_tokens": 0},
                                "output_tokens_details": {"reasoning_tokens": 0}});
    vec![
        json!({"type": "response.created", "response": response("in_progress", json!([]))}),
        json!({"type": "response.in_progress", "response": response("in_progress", json!([]))}),
        json!({"type": "response.output_item.added", "output_index": 0,
               "item": {"type": "message", "id": "msg_1", "role": "assistant",
                        "status": "in_progress", "content": []}}),
        json!({"type": "response.output_text.delta", "item_id": "msg_1",
               "output_index": 0, "content_index": 0, "delta": text}),
        json!({"type": "response.output_text.done", "item_id": "msg_1",
               "output_index": 0, "content_index": 0, "text": text}),
        json!({"type": "response.output_item.done", "output_index": 0, "item": message}),
        json!({"type": "response.completed", "response": completed}),
    ]
}

/// Start a fake OpenAI WebSocket endpoint; returns its HTTP base URL.
// The handshake callback's error type is fixed by tungstenite.
#[allow(clippy::result_large_err)]
async fn start_server(log: Arc<ServerLog>) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
    let addr = listener.local_addr().expect("addr");
    tokio::spawn(async move {
        let mut turn = 0usize;
        while let Ok((tcp, _)) = listener.accept().await {
            log.connections.fetch_add(1, Ordering::SeqCst);
            let log = log.clone();
            let header_log = log.clone();
            let callback = move |req: &Request, res: HsResponse| {
                assert_eq!(req.uri().path(), "/v1/responses");
                let auth = req
                    .headers()
                    .get("authorization")
                    .and_then(|v| v.to_str().ok())
                    .unwrap_or_default()
                    .to_string();
                header_log
                    .auth_headers
                    .lock()
                    .expect("auth lock")
                    .push(auth);
                Ok(res)
            };
            let mut ws = tokio_tungstenite::accept_hdr_async(tcp, callback)
                .await
                .expect("handshake");
            while let Some(Ok(Message::Text(text))) = ws.next().await {
                let request: Value = serde_json::from_str(&text).expect("json request");
                log.requests
                    .lock()
                    .expect("requests lock")
                    .push(request.clone());
                turn += 1;
                let model = request["model"].as_str().unwrap_or_default().to_string();
                let text = request["input"][0]["content"]
                    .as_str()
                    .unwrap_or_default()
                    .to_string();
                for frame in reply_frames(turn, &model, &text) {
                    ws.send(Message::Text(frame.to_string().into()))
                        .await
                        .expect("send");
                }
            }
        }
    });
    format!("http://{addr}/v1")
}

fn provider(base_url: &str) -> OpenAIProvider {
    OpenAIProvider::with_base_url("sk-test", base_url).with_transport(TransportMode::WebSocket)
}

#[tokio::test]
async fn streams_turns_over_one_pooled_socket() {
    let log = Arc::new(ServerLog::default());
    let provider = provider(&start_server(log.clone()).await);
    assert_eq!(provider.transport(), TransportMode::WebSocket);

    for prompt in ["first", "second"] {
        let request = CreateResponseRequest::text("gpt-6-astra", prompt).with_stream();
        let events: Vec<StreamEvent> = provider
            .complete_stream(request)
            .await
            .expect("stream")
            .map(|e| e.expect("event"))
            .collect()
            .await;

        assert!(matches!(events[0], StreamEvent::ResponseCreated { .. }));
        let deltas: String = events
            .iter()
            .filter_map(|e| match e {
                StreamEvent::OutputTextDelta { delta, .. } => Some(delta.as_str()),
                _ => None,
            })
            .collect();
        assert_eq!(deltas, prompt);
        let Some(StreamEvent::ResponseCompleted { response }) = events.last() else {
            panic!("last event should be response.completed: {events:?}");
        };
        assert_eq!(response.text(), prompt);
        assert_eq!(response.usage.as_ref().map(|u| u.input_tokens), Some(12));
    }

    assert_eq!(
        log.connections.load(Ordering::SeqCst),
        1,
        "second turn reuses the socket"
    );
    assert_eq!(
        log.auth_headers.lock().expect("auth lock").as_slice(),
        ["Bearer sk-test"]
    );
    let requests = log.requests.lock().expect("requests lock");
    assert_eq!(requests.len(), 2);
    for request in requests.iter() {
        assert_eq!(request["type"], "response.create");
        assert_eq!(request["store"], false);
        assert!(request.get("stream").is_none());
    }
}

#[tokio::test]
async fn complete_collects_the_final_response() {
    let log = Arc::new(ServerLog::default());
    let provider = provider(&start_server(log.clone()).await);

    let response = provider
        .complete(CreateResponseRequest::text("gpt-6-astra", "hello"))
        .await
        .expect("response");
    assert_eq!(response.id, "resp_1");
    assert_eq!(response.text(), "hello");
    assert!(response.is_success());
}

#[tokio::test]
async fn cancelled_stream_does_not_poison_the_pool() {
    let log = Arc::new(ServerLog::default());
    let provider = provider(&start_server(log.clone()).await);

    // Read one event, then drop the stream mid-turn.
    let mut stream = provider
        .complete_stream(CreateResponseRequest::text("gpt-6-astra", "abandoned").with_stream())
        .await
        .expect("stream");
    stream.next().await.expect("first event").expect("ok");
    drop(stream);

    // The next turn must not see the abandoned turn's frames.
    let response = provider
        .complete(CreateResponseRequest::text("gpt-6-astra", "fresh"))
        .await
        .expect("response");
    assert_eq!(response.text(), "fresh");
    assert_eq!(log.connections.load(Ordering::SeqCst), 2);
}
