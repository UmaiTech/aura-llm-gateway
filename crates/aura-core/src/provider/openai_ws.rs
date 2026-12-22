//! OpenAI WebSocket mode for the Responses API.
//!
//! In WebSocket mode the gateway keeps a socket to `/v1/responses` open and
//! sends each turn as a `response.create` client event. The server streams
//! the normal Responses events back on the same socket. See
//! <https://developers.openai.com/api/docs/guides/websocket-mode>.
//!
//! This file only holds the OpenAI-specific parts: the payload builder
//! ([`build_response_create`]) and the event decoder ([`OpenAIWsDecoder`]).
//! Pooling, retries and timeouts come from [`crate::transport`].
//!
//! Every turn is sent with `store: false` and the full input, so it works
//! for zero-data-retention orgs and never depends on server-side state
//! from an earlier turn.

use std::sync::Arc;
use std::time::Duration;

use aura_types::{
    ContentPart, CreateResponseRequest, FunctionCallItem, IncompleteReason, InputContent,
    InputItem, Item, ItemStatus, MessageItem, ReasoningItem, Response, ResponseError,
    ResponseStatus, Role, StreamEvent, Tool, ToolChoice, ToolChoiceAuto, Usage,
};
use serde_json::{json, Map, Value};

use super::cache::prompt_cache_key;
use super::ProviderError;
use crate::transport::{
    SessionPool, SessionPoolConfig, TurnDecodeError, TurnDecoder, TurnStep, WebSocketConnector,
};

/// OpenAI closes a WebSocket after 60 minutes; retire ours well before.
const MAX_CONNECTION_AGE: Duration = Duration::from_secs(50 * 60);

/// Longest silence allowed between two server events in one turn.
/// Reasoning models can think for minutes before the first delta.
pub(crate) const FRAME_TIMEOUT: Duration = Duration::from_secs(300);

/// Error code OpenAI sends when a socket hits its 60-minute limit.
const CONNECTION_LIMIT_CODE: &str = "websocket_connection_limit_reached";

/// Turn an HTTP API base URL (`https://api.openai.com/v1`) into the
/// WebSocket endpoint (`wss://api.openai.com/v1/responses`).
pub(crate) fn websocket_url(base_url: &str) -> String {
    let base = base_url.trim_end_matches('/');
    let base = if let Some(rest) = base.strip_prefix("https://") {
        format!("wss://{rest}")
    } else if let Some(rest) = base.strip_prefix("http://") {
        format!("ws://{rest}")
    } else {
        base.to_string()
    };
    format!("{base}/responses")
}

/// Build the session pool for an OpenAI WebSocket transport.
pub(crate) fn session_pool(base_url: &str, api_key: &str) -> Arc<SessionPool> {
    let connector = WebSocketConnector::new("openai", websocket_url(base_url))
        .header("Authorization", format!("Bearer {api_key}"));
    Arc::new(SessionPool::new(
        Arc::new(connector),
        SessionPoolConfig {
            max_age: MAX_CONNECTION_AGE,
            ..SessionPoolConfig::default()
        },
    ))
}

// ============================================================================
// Request: CreateResponseRequest -> response.create
// ============================================================================

/// Build the `response.create` client event for one turn.
///
/// `stream` and `background` are not sent: streaming is implicit on the
/// socket and background mode is not supported there.
pub(crate) fn build_response_create(request: &CreateResponseRequest) -> Value {
    let mut event = Map::new();
    event.insert("type".into(), json!("response.create"));
    event.insert("model".into(), json!(request.model));
    event.insert("store".into(), json!(false));
    event.insert(
        "input".into(),
        Value::Array(request.input.iter().map(input_item).collect()),
    );
    if let Some(instructions) = &request.instructions {
        event.insert("instructions".into(), json!(instructions));
    }
    if let Some(max) = request.max_output_tokens {
        event.insert("max_output_tokens".into(), json!(max));
    }
    if let Some(t) = request.temperature {
        event.insert("temperature".into(), json!(t));
    }
    if let Some(p) = request.top_p {
        event.insert("top_p".into(), json!(p));
    }
    if let Some(tools) = request.tools.as_ref().filter(|t| !t.is_empty()) {
        event.insert(
            "tools".into(),
            Value::Array(tools.iter().map(tool).collect()),
        );
    }
    if let Some(choice) = &request.tool_choice {
        event.insert("tool_choice".into(), tool_choice(choice));
    }
    if let Some(user) = &request.user {
        event.insert("user".into(), json!(user));
    }
    event.insert("prompt_cache_key".into(), json!(prompt_cache_key(request)));
    Value::Object(event)
}

fn role_str(role: Role) -> &'static str {
    match role {
        Role::User => "user",
        Role::Assistant => "assistant",
        Role::System => "system",
        // The Responses API has no "tool" message role; tool results are
        // `function_call_output` items. A stray tool-role message is
        // passed as user text so its content is not lost.
        Role::Tool => "user",
    }
}

fn input_item(item: &InputItem) -> Value {
    match item {
        InputItem::Message { role, content } => {
            let content = match content {
                InputContent::Text(text) => json!(text),
                InputContent::Parts(parts) => {
                    Value::Array(parts.iter().map(|part| content_part(*role, part)).collect())
                }
            };
            json!({"type": "message", "role": role_str(*role), "content": content})
        }
        InputItem::FunctionCall {
            call_id,
            name,
            arguments,
        } => json!({
            "type": "function_call",
            "call_id": call_id,
            "name": name,
            "arguments": arguments,
        }),
        InputItem::FunctionCallOutput { call_id, output } => json!({
            "type": "function_call_output",
            "call_id": call_id,
            "output": output,
        }),
    }
}

fn content_part(role: Role, part: &ContentPart) -> Value {
    // Assistant history is `output_text`; everything else is input.
    let text_type = if role == Role::Assistant {
        "output_text"
    } else {
        "input_text"
    };
    match part {
        ContentPart::Text { text } => json!({"type": text_type, "text": text}),
        ContentPart::Image {
            url,
            data,
            media_type,
        } => {
            let url = match (url, data) {
                (Some(url), _) => url.clone(),
                (None, Some(data)) => format!(
                    "data:{};base64,{}",
                    media_type.as_deref().unwrap_or("image/png"),
                    data
                ),
                (None, None) => {
                    return json!({"type": text_type, "text": "[Invalid image]"});
                }
            };
            json!({"type": "input_image", "image_url": url})
        }
        // Same placeholder as the HTTP path: audio input is not mapped.
        ContentPart::Audio { data, media_type } => json!({
            "type": text_type,
            "text": format!(
                "[Audio: {} bytes, type: {}]",
                data.len(),
                media_type.as_deref().unwrap_or("audio/mp3")
            ),
        }),
    }
}

fn tool(tool: &Tool) -> Value {
    match tool {
        // Responses API tools are flat: no nested `function` object.
        Tool::Function { function } => {
            let mut value = Map::new();
            value.insert("type".into(), json!("function"));
            value.insert("name".into(), json!(function.name));
            if let Some(description) = &function.description {
                value.insert("description".into(), json!(description));
            }
            value.insert(
                "parameters".into(),
                function
                    .parameters
                    .clone()
                    .unwrap_or_else(|| json!({"type": "object", "properties": {}})),
            );
            if let Some(strict) = function.strict {
                value.insert("strict".into(), json!(strict));
            }
            Value::Object(value)
        }
    }
}

fn tool_choice(choice: &ToolChoice) -> Value {
    match choice {
        ToolChoice::Auto(ToolChoiceAuto::Auto) => json!("auto"),
        ToolChoice::Auto(ToolChoiceAuto::Required) => json!("required"),
        ToolChoice::Auto(ToolChoiceAuto::None) => json!("none"),
        ToolChoice::Function { function, .. } => {
            json!({"type": "function", "name": function.name})
        }
    }
}

// ============================================================================
// Response: server events -> StreamEvent
// ============================================================================

/// Decodes OpenAI Responses server events into Open Responses events.
#[derive(Debug, Clone)]
pub(crate) struct OpenAIWsDecoder {
    model: String,
}

impl OpenAIWsDecoder {
    pub(crate) fn new(model: impl Into<String>) -> Self {
        Self {
            model: model.into(),
        }
    }
}

fn usize_field(frame: &Value, key: &str) -> usize {
    frame
        .get(key)
        .and_then(Value::as_u64)
        .map(|v| v as usize)
        .unwrap_or(0)
}

fn str_field(frame: &Value, key: &str) -> String {
    frame
        .get(key)
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string()
}

impl TurnDecoder for OpenAIWsDecoder {
    fn decode(&mut self, frame: Value) -> Result<TurnStep, TurnDecodeError> {
        let kind = frame
            .get("type")
            .and_then(Value::as_str)
            .unwrap_or_default();
        let output_index = usize_field(&frame, "output_index");
        let content_index = usize_field(&frame, "content_index");

        let event = match kind {
            "response.created" | "response.in_progress" => {
                let response = self.response(&frame)?;
                if kind == "response.created" {
                    StreamEvent::response_created(response)
                } else {
                    StreamEvent::response_in_progress(response)
                }
            }
            "response.completed"
            | "response.incomplete"
            | "response.failed"
            | "response.cancelled" => {
                let response = self.response(&frame)?;
                let event = match kind {
                    "response.completed" => StreamEvent::response_completed(response),
                    "response.incomplete" => StreamEvent::response_incomplete(response),
                    "response.failed" => StreamEvent::response_failed(response),
                    _ => StreamEvent::ResponseCancelled { response },
                };
                return Ok(TurnStep::finish(vec![event]));
            }
            "response.output_item.added" | "response.output_item.done" => {
                let Some(item) = frame.get("item").and_then(output_item) else {
                    // Built-in tool items (web search, etc.) have no
                    // Open Responses equivalent yet.
                    return Ok(TurnStep::default());
                };
                if kind == "response.output_item.added" {
                    StreamEvent::output_item_added(output_index, item)
                } else {
                    StreamEvent::output_item_done(output_index, item)
                }
            }
            "response.content_part.added" | "response.content_part.done" => {
                let part_type = match frame
                    .pointer("/part/type")
                    .and_then(Value::as_str)
                    .unwrap_or("output_text")
                {
                    "output_text" => "text".to_string(),
                    other => other.to_string(),
                };
                if kind == "response.content_part.added" {
                    StreamEvent::content_part_added(output_index, content_index, part_type)
                } else {
                    StreamEvent::ContentPartDone {
                        output_index,
                        content_index,
                        part_type,
                    }
                }
            }
            "response.output_text.delta" | "response.refusal.delta" => {
                StreamEvent::output_text_delta(
                    output_index,
                    content_index,
                    str_field(&frame, "delta"),
                )
            }
            "response.output_text.done" => StreamEvent::output_text_done(
                output_index,
                content_index,
                str_field(&frame, "text"),
            ),
            "response.refusal.done" => StreamEvent::output_text_done(
                output_index,
                content_index,
                str_field(&frame, "refusal"),
            ),
            "response.function_call_arguments.delta" => StreamEvent::FunctionCallArgumentsDelta {
                output_index,
                delta: str_field(&frame, "delta"),
            },
            "response.function_call_arguments.done" => StreamEvent::FunctionCallArgumentsDone {
                output_index,
                arguments: str_field(&frame, "arguments"),
            },
            "response.reasoning_summary_text.delta" | "response.reasoning_text.delta" => {
                StreamEvent::ReasoningDelta {
                    output_index,
                    delta: str_field(&frame, "delta"),
                }
            }
            "response.reasoning_summary_text.done" | "response.reasoning_text.done" => {
                StreamEvent::ReasoningDone {
                    output_index,
                    text: str_field(&frame, "text"),
                }
            }
            "error" => return Err(error_event(&frame)),
            // Other events (annotations, audio, built-in tool progress) are
            // not part of the Open Responses stream yet.
            _ => return Ok(TurnStep::default()),
        };
        Ok(TurnStep::events(vec![event]))
    }
}

impl OpenAIWsDecoder {
    fn response(&self, frame: &Value) -> Result<Response, TurnDecodeError> {
        let Some(raw) = frame.get("response") else {
            return Err(TurnDecodeError::Fatal(ProviderError::parse_error(
                "response event without a response object",
            )));
        };
        Ok(response_object(raw, &self.model))
    }
}

/// Map a Responses API `response` object to an Open Responses [`Response`].
fn response_object(raw: &Value, fallback_model: &str) -> Response {
    let status = match raw.get("status").and_then(Value::as_str) {
        Some("completed") => ResponseStatus::Completed,
        Some("failed") => ResponseStatus::Failed,
        Some("incomplete") => ResponseStatus::Incomplete,
        Some("cancelled") => ResponseStatus::Cancelled,
        _ => ResponseStatus::InProgress,
    };
    let model = raw
        .get("model")
        .and_then(Value::as_str)
        .unwrap_or(fallback_model);
    let mut builder = Response::builder(str_field(raw, "id"), model).status(status);
    if let Some(created_at) = raw.get("created_at").and_then(Value::as_i64) {
        builder = builder.created_at(created_at);
    }
    if let Some(output) = raw.get("output").and_then(Value::as_array) {
        builder = builder.outputs(output.iter().filter_map(output_item).collect());
    }
    if let Some(usage) = raw.get("usage").filter(|u| u.is_object()) {
        builder = builder.usage(usage_object(usage));
    }
    let mut response = builder.build();
    if status == ResponseStatus::Failed {
        let error = raw.get("error");
        response.error = Some(ResponseError::new(
            error
                .and_then(|e| e.get("code"))
                .and_then(Value::as_str)
                .unwrap_or("provider_error"),
            error
                .and_then(|e| e.get("message"))
                .and_then(Value::as_str)
                .unwrap_or("OpenAI reported the response as failed"),
        ));
    }
    if status == ResponseStatus::Incomplete {
        let reason = raw
            .pointer("/incomplete_details/reason")
            .and_then(Value::as_str);
        response.incomplete_reason = Some(match reason {
            Some("max_output_tokens") => IncompleteReason::MaxTokens,
            Some("content_filter") => IncompleteReason::ContentFilter,
            _ => IncompleteReason::Unknown,
        });
    }
    response
}

fn usage_object(raw: &Value) -> Usage {
    let num = |path: &str| {
        raw.pointer(path)
            .and_then(Value::as_u64)
            .map(|v| v.min(u32::MAX as u64) as u32)
    };
    let mut usage = Usage::new(
        num("/input_tokens").unwrap_or(0),
        num("/output_tokens").unwrap_or(0),
    )
    .with_cache_hits(num("/input_tokens_details/cached_tokens").unwrap_or(0));
    if let Some(reasoning) = num("/output_tokens_details/reasoning_tokens").filter(|r| *r > 0) {
        usage = usage.with_reasoning(reasoning);
    }
    usage
}

fn item_status(raw: &Value) -> ItemStatus {
    match raw.get("status").and_then(Value::as_str) {
        Some("completed") => ItemStatus::Completed,
        Some("incomplete") => ItemStatus::Incomplete,
        Some("failed") => ItemStatus::Failed,
        _ => ItemStatus::InProgress,
    }
}

/// Map one Responses API output item. Item types without an Open
/// Responses equivalent return `None`.
fn output_item(raw: &Value) -> Option<Item> {
    let id = str_field(raw, "id");
    let status = item_status(raw);
    match raw.get("type").and_then(Value::as_str)? {
        "message" => {
            let content = raw
                .get("content")
                .and_then(Value::as_array)
                .map(|parts| {
                    parts
                        .iter()
                        .filter_map(|part| {
                            let text = match part.get("type").and_then(Value::as_str)? {
                                "output_text" | "text" => part.get("text"),
                                "refusal" => part.get("refusal"),
                                _ => None,
                            }?;
                            Some(ContentPart::text(text.as_str()?))
                        })
                        .collect()
                })
                .unwrap_or_default();
            Some(Item::Message(MessageItem {
                id,
                role: Role::Assistant,
                content,
                status,
            }))
        }
        "function_call" => {
            let mut call = FunctionCallItem::new(
                id,
                str_field(raw, "call_id"),
                str_field(raw, "name"),
                str_field(raw, "arguments"),
            );
            call.status = status;
            Some(Item::FunctionCall(call))
        }
        "reasoning" => {
            let summary: Vec<&str> = raw
                .get("summary")
                .and_then(Value::as_array)
                .map(|parts| {
                    parts
                        .iter()
                        .filter_map(|p| p.get("text").and_then(Value::as_str))
                        .collect()
                })
                .unwrap_or_default();
            Some(Item::Reasoning(ReasoningItem {
                id,
                content: Vec::new(),
                summary: (!summary.is_empty()).then(|| summary.join("\n\n")),
                status,
            }))
        }
        _ => None,
    }
}

/// Map an `error` server event to a provider error.
fn error_event(frame: &Value) -> TurnDecodeError {
    // The error details live under `error`; tolerate a flat shape too.
    let error = frame.get("error").unwrap_or(frame);
    let code = str_field(error, "code");
    let message = error
        .get("message")
        .and_then(Value::as_str)
        .unwrap_or("OpenAI WebSocket error")
        .to_string();
    let param = error
        .get("param")
        .and_then(Value::as_str)
        .map(str::to_string);
    let status = frame
        .get("status")
        .and_then(Value::as_u64)
        .map(|s| s as u16)
        .unwrap_or(400);

    if code == CONNECTION_LIMIT_CODE {
        return TurnDecodeError::Reconnect(ProviderError::network(message));
    }
    let error = match (code.as_str(), status) {
        ("rate_limit_exceeded", _) | (_, 429) => ProviderError::rate_limit(message),
        ("invalid_api_key", _) | (_, 401) | (_, 403) => ProviderError::authentication(message),
        ("model_not_found", _) => ProviderError::model_not_found(message),
        (_, 400) => ProviderError::InvalidRequest { message, param },
        (_, 500..=599) => ProviderError::service_unavailable(message),
        _ => ProviderError::ProviderError {
            status_code: status,
            message,
            error_type: (!code.is_empty()).then_some(code),
        },
    };
    TurnDecodeError::Fatal(error)
}

#[cfg(test)]
mod tests {
    use super::*;
    use aura_types::FunctionDefinition;

    fn decode(frame: Value) -> Result<TurnStep, TurnDecodeError> {
        OpenAIWsDecoder::new("gpt-6-astra").decode(frame)
    }

    #[test]
    fn websocket_url_from_base() {
        assert_eq!(
            websocket_url("https://api.openai.com/v1"),
            "wss://api.openai.com/v1/responses"
        );
        assert_eq!(
            websocket_url("http://127.0.0.1:9000/v1/"),
            "ws://127.0.0.1:9000/v1/responses"
        );
    }

    #[test]
    fn response_create_uses_responses_api_shape() {
        let mut request = CreateResponseRequest::new(
            "gpt-6-astra",
            vec![
                InputItem::Message {
                    role: Role::User,
                    content: InputContent::Text("What's the weather?".into()),
                },
                InputItem::FunctionCall {
                    call_id: "call_1".into(),
                    name: "get_weather".into(),
                    arguments: "{\"city\":\"Stockholm\"}".into(),
                },
                InputItem::FunctionCallOutput {
                    call_id: "call_1".into(),
                    output: "{\"temp\":4}".into(),
                },
            ],
        )
        .with_instructions("Be brief")
        .with_max_tokens(256)
        .with_tools(vec![Tool::function(
            FunctionDefinition::new("get_weather").with_description("Weather lookup"),
        )])
        .with_stream();
        request.tool_choice = Some(ToolChoice::function("get_weather"));

        let event = build_response_create(&request);
        assert_eq!(event["type"], "response.create");
        assert_eq!(event["model"], "gpt-6-astra");
        assert_eq!(event["store"], false);
        assert_eq!(event["instructions"], "Be brief");
        assert_eq!(event["max_output_tokens"], 256);
        assert!(event.get("stream").is_none(), "stream is implicit");
        assert!(event.get("background").is_none());
        assert!(event["prompt_cache_key"]
            .as_str()
            .is_some_and(|k| k.starts_with("aura-")));

        let input = event["input"].as_array().expect("input array");
        assert_eq!(input[0]["type"], "message");
        assert_eq!(input[0]["role"], "user");
        assert_eq!(input[0]["content"], "What's the weather?");
        assert_eq!(input[1]["type"], "function_call");
        assert_eq!(input[1]["call_id"], "call_1");
        assert_eq!(input[2]["type"], "function_call_output");
        assert_eq!(input[2]["output"], "{\"temp\":4}");

        let tools = event["tools"].as_array().expect("tools");
        assert_eq!(tools[0]["type"], "function");
        assert_eq!(tools[0]["name"], "get_weather");
        assert!(tools[0].get("function").is_none(), "flat tool shape");
        assert_eq!(
            event["tool_choice"],
            json!({"type": "function", "name": "get_weather"})
        );
    }

    #[test]
    fn content_parts_map_to_input_and_output_text() {
        let request = CreateResponseRequest::new(
            "gpt-6-astra",
            vec![
                InputItem::Message {
                    role: Role::User,
                    content: InputContent::Parts(vec![
                        ContentPart::text("Describe"),
                        ContentPart::image_data("aGk=", "image/jpeg"),
                    ]),
                },
                InputItem::Message {
                    role: Role::Assistant,
                    content: InputContent::Parts(vec![ContentPart::text("A cat.")]),
                },
            ],
        );
        let event = build_response_create(&request);
        let user = &event["input"][0]["content"];
        assert_eq!(user[0], json!({"type": "input_text", "text": "Describe"}));
        assert_eq!(
            user[1],
            json!({"type": "input_image", "image_url": "data:image/jpeg;base64,aGk="})
        );
        assert_eq!(event["input"][1]["content"][0]["type"], "output_text");
    }

    #[test]
    fn text_stream_decodes_to_open_responses_events() {
        let step = decode(json!({
            "type": "response.created",
            "response": {"id": "resp_1", "model": "gpt-6-astra", "status": "in_progress", "created_at": 1, "output": []}
        }))
        .expect("created");
        assert!(matches!(
            &step.events[0],
            StreamEvent::ResponseCreated { response } if response.id == "resp_1"
        ));
        assert!(!step.done);

        let step = decode(json!({
            "type": "response.output_text.delta",
            "item_id": "msg_1", "output_index": 0, "content_index": 0, "delta": "Hel"
        }))
        .expect("delta");
        assert!(matches!(
            &step.events[0],
            StreamEvent::OutputTextDelta { delta, .. } if delta == "Hel"
        ));

        let step = decode(json!({
            "type": "response.completed",
            "response": {
                "id": "resp_1", "model": "gpt-6-astra", "status": "completed", "created_at": 1,
                "output": [{
                    "type": "message", "id": "msg_1", "role": "assistant", "status": "completed",
                    "content": [{"type": "output_text", "text": "Hello", "annotations": []}]
                }],
                "usage": {
                    "input_tokens": 100, "output_tokens": 5, "total_tokens": 105,
                    "input_tokens_details": {"cached_tokens": 64},
                    "output_tokens_details": {"reasoning_tokens": 0}
                }
            }
        }))
        .expect("completed");
        assert!(step.done);
        let StreamEvent::ResponseCompleted { response } = &step.events[0] else {
            panic!("expected response.completed");
        };
        assert_eq!(response.text(), "Hello");
        let usage = response.usage.as_ref().expect("usage");
        assert_eq!(usage.input_tokens, 100);
        assert_eq!(usage.output_tokens, 5);
        assert_eq!(usage.cached_tokens, Some(64));
    }

    #[test]
    fn function_call_items_decode() {
        let step = decode(json!({
            "type": "response.output_item.done", "output_index": 1,
            "item": {"type": "function_call", "id": "fc_1", "call_id": "call_9",
                     "name": "lookup", "arguments": "{}", "status": "completed"}
        }))
        .expect("item");
        let StreamEvent::OutputItemDone { output_index, item } = &step.events[0] else {
            panic!("expected output_item.done");
        };
        assert_eq!(*output_index, 1);
        let Item::FunctionCall(call) = item else {
            panic!("expected function call");
        };
        assert_eq!(call.call_id, "call_9");
        assert_eq!(call.status, ItemStatus::Completed);
    }

    #[test]
    fn incomplete_and_failed_responses_end_the_turn() {
        let step = decode(json!({
            "type": "response.incomplete",
            "response": {"id": "r", "status": "incomplete", "output": [],
                         "incomplete_details": {"reason": "max_output_tokens"}}
        }))
        .expect("incomplete");
        assert!(step.done);
        let StreamEvent::ResponseIncomplete { response } = &step.events[0] else {
            panic!("expected response.incomplete");
        };
        assert_eq!(
            response.incomplete_reason,
            Some(IncompleteReason::MaxTokens)
        );

        let step = decode(json!({
            "type": "response.failed",
            "response": {"id": "r", "status": "failed", "output": [],
                         "error": {"code": "server_error", "message": "boom"}}
        }))
        .expect("failed");
        assert!(step.done);
        let StreamEvent::ResponseFailed { response } = &step.events[0] else {
            panic!("expected response.failed");
        };
        assert_eq!(
            response.error.as_ref().map(|e| e.code.as_str()),
            Some("server_error")
        );
    }

    #[test]
    fn connection_limit_error_asks_for_reconnect() {
        let err = decode(json!({
            "type": "error", "status": 400,
            "error": {"type": "invalid_request_error", "code": CONNECTION_LIMIT_CODE,
                      "message": "Connection limit reached"}
        }))
        .expect_err("error event");
        assert!(matches!(err, TurnDecodeError::Reconnect(_)));
    }

    #[test]
    fn request_errors_are_fatal_with_param() {
        let err = decode(json!({
            "type": "error", "status": 400,
            "error": {"type": "invalid_request_error", "code": "invalid_value",
                      "message": "Bad temperature", "param": "temperature"}
        }))
        .expect_err("error event");
        let TurnDecodeError::Fatal(ProviderError::InvalidRequest { param, .. }) = err else {
            panic!("expected fatal invalid request");
        };
        assert_eq!(param.as_deref(), Some("temperature"));
    }

    #[test]
    fn unknown_events_are_ignored() {
        let step =
            decode(json!({"type": "response.output_text.annotation.added"})).expect("ignored");
        assert!(step.events.is_empty());
        assert!(!step.done);
    }
}
