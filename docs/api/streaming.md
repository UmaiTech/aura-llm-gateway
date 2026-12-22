# Streaming Responses

Aura supports Server-Sent Events (SSE) for streaming responses, allowing you to receive tokens as they're generated.

## Enable Streaming

Set `stream: true` in your request:

```bash
curl -X POST http://localhost:8080/v1/responses \
  -H "Content-Type: application/json" \
  -d '{
    "model": "gpt-5.4-nano",
    "input": [
      {"type": "message", "role": "user", "content": "Tell me a story"}
    ],
    "stream": true
  }'
```

## Event Format

Streaming responses use the SSE format:

```
event: response.in_progress
data: {"type":"response.in_progress","response":{...}}

event: response.output_item.added
data: {"type":"response.output_item.added","item":{...}}

event: response.output_text.delta
data: {"type":"response.output_text.delta","delta":"Once"}

event: response.output_text.delta
data: {"type":"response.output_text.delta","delta":" upon"}

event: response.completed
data: {"type":"response.completed","response":{...}}
```

## Event Types

### response.in_progress
Sent when the response starts. Contains the initial response object.

```json
{
  "type": "response.in_progress",
  "response": {
    "id": "resp_abc",
    "status": "in_progress",
    "output": []
  }
}
```

### response.output_item.added
Sent when a new output item is added (message or function call).

```json
{
  "type": "response.output_item.added",
  "output_index": 0,
  "item": {
    "type": "message",
    "id": "msg_xyz",
    "role": "assistant",
    "content": []
  }
}
```

### response.output_text.delta
Sent for each text chunk. This is the most frequent event during generation.

```json
{
  "type": "response.output_text.delta",
  "output_index": 0,
  "content_index": 0,
  "delta": "Hello"
}
```

### response.function_call_arguments.delta
Sent when streaming function call arguments.

```json
{
  "type": "response.function_call_arguments.delta",
  "output_index": 0,
  "delta": "{\"location\":"
}
```

### response.completed
Final event with the complete response, including usage and Aura metadata.

```json
{
  "type": "response.completed",
  "response": {
    "id": "resp_abc",
    "status": "completed",
    "output": [...],
    "usage": {
      "input_tokens": 25,
      "output_tokens": 100,
      "cost_usd": 0.00045
    },
    "metadata": {
      "aura": {
        "provider": "openai",
        "gateway_version": "0.1.7"
      }
    }
  }
}
```

### response.failed
Sent if the response fails.

```json
{
  "type": "response.failed",
  "response": {
    "status": "failed",
    "error": {
      "code": "server_error",
      "message": "Provider returned an error"
    }
  }
}
```

## Python SDK (Recommended)

The Python SDK handles SSE parsing automatically:

```python
from aura import AuraClient

client = AuraClient(base_url="http://localhost:8080")

# Streaming with typed events
for event in client.responses.create(
    model="gpt-5.4-nano",
    input="Tell me a story",
    stream=True
):
    if event.type == "response.output_text.delta":
        print(event.delta, end="", flush=True)
    elif event.type == "response.completed":
        print(f"\n\nCost: ${event.response.usage.cost_usd:.6f}")
```

### Async Streaming

```python
from aura import AsyncAuraClient

async with AsyncAuraClient() as client:
    stream = await client.responses.create(
        model="gpt-5.4-nano",
        input="Tell me a story",
        stream=True
    )
    async for event in stream:
        if event.type == "response.output_text.delta":
            print(event.delta, end="", flush=True)
```

### Stream Event Types

The SDK provides typed event classes:

```python
from aura.types import (
    ResponseCreatedEvent,
    ResponseInProgressEvent,
    ResponseCompletedEvent,
    TextDeltaEvent,
    TextDoneEvent,
    FunctionCallDeltaEvent,
    FunctionCallDoneEvent,
    OutputItemAddedEvent,
    ErrorEvent,
)

for event in client.responses.create(..., stream=True):
    match event.type:
        case "response.output_text.delta":
            print(event.delta, end="")
        case "response.function_call.done":
            print(f"Tool call: {event.item.name}")
        case "response.completed":
            print(f"Done! Tokens: {event.response.usage.total_tokens}")
```

## JavaScript Example

```javascript
const response = await fetch('http://localhost:8080/v1/responses', {
  method: 'POST',
  headers: { 'Content-Type': 'application/json' },
  body: JSON.stringify({
    model: 'gpt-5.4-nano',
    input: [{ type: 'message', role: 'user', content: 'Hello!' }],
    stream: true
  })
});

const reader = response.body.getReader();
const decoder = new TextDecoder();

while (true) {
  const { done, value } = await reader.read();
  if (done) break;

  const chunk = decoder.decode(value);
  const lines = chunk.split('\n');

  for (const line of lines) {
    if (line.startsWith('data: ')) {
      const data = line.slice(6);
      if (data === '[DONE]') continue;

      const event = JSON.parse(data);

      if (event.type === 'response.output_text.delta') {
        process.stdout.write(event.delta);
      } else if (event.type === 'response.completed') {
        console.log('\n\nUsage:', event.response.usage);
      }
    }
  }
}
```

## Python (Raw HTTP)

If you prefer not to use the SDK:

```python
import requests
import json

response = requests.post(
    'http://localhost:8080/v1/responses',
    json={
        'model': 'gpt-5.4-nano',
        'input': [{'type': 'message', 'role': 'user', 'content': 'Hello!'}],
        'stream': True
    },
    stream=True
)

for line in response.iter_lines():
    if line:
        line = line.decode('utf-8')
        if line.startswith('data: '):
            data = line[6:]
            if data == '[DONE]':
                continue

            event = json.loads(data)

            if event['type'] == 'response.output_text.delta':
                print(event['delta'], end='', flush=True)
            elif event['type'] == 'response.completed':
                print(f"\n\nUsage: {event['response']['usage']}")
```

## Keep-Alive

Streaming connections include periodic keep-alive comments to prevent timeouts:

```
: keep-alive
```

The default interval is 15 seconds.

## Upstream transport (OpenAI WebSocket mode)

How the gateway talks to the provider is separate from how your client
talks to the gateway. Clients always use HTTP/SSE as described above.

For OpenAI, the gateway can keep persistent
[WebSocket mode](https://developers.openai.com/api/docs/guides/websocket-mode)
connections to the Responses API open and send each turn over one of them,
instead of opening a new HTTPS request per turn. This removes per-turn
connection setup, which adds up in agent loops with many short turns.

```bash
AURA_OPENAI_TRANSPORT=websocket   # default: http
```

Behaviour in WebSocket mode:

- Connections are pooled (up to 8 idle), reused turn after turn, and
  retired after 50 minutes, ahead of OpenAI's 60-minute limit.
- Each turn is sent with `store: false` and the full input, so it works for
  zero-data-retention organizations.
- If a reused connection turns out to be closed, or OpenAI reports
  `websocket_connection_limit_reached`, the turn is retried once on a new
  connection before any event reaches your client.
- If your client disconnects mid-stream, that connection is closed rather
  than returned to the pool.
- Requests that use logprobs-based validation still go over HTTP, the only
  path that returns logprobs today.

The transport layer (`aura_core::transport`) is provider-agnostic, so other
providers with a socket API can use the same pooling and retry logic.

