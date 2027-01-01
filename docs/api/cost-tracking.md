# Cost Tracking & Aura Metadata

Aura automatically enriches every response with cost information, provider details, and agentic workflow metadata. This enables comprehensive tracking without maintaining your own pricing data.

## How It Works

1. The gateway maintains pricing data for all supported models
2. When a response completes, cost is calculated from token usage
3. The `cost_usd` field is added to the `usage` object
4. Agentic metadata is extracted from the response output

## Response Metadata

Every response includes Aura-specific metadata:

```json
{
  "usage": {
    "input_tokens": 100,
    "output_tokens": 50,
    "total_tokens": 150,
    "cached_tokens": 0,
    "reasoning_tokens": 0,
    "cost_usd": 0.00075
  },
  "metadata": {
    "aura": {
      "request_id": "aura_550e8400-e29b-41d4-a716-446655440000",
      "model": "gpt-5.4-mini",
      "provider": "openai",
      "gateway_version": "0.1.7",
      "latency_ms": 523,
      "agentic": {
        "output_items_count": 2,
        "has_tool_calls": true,
        "tool_calls_count": 1,
        "tools_used": ["web_search"],
        "requires_action": false,
        "has_reasoning": false
      }
    }
  }
}
```

## Metadata Fields

| Field | Description |
|-------|-------------|
| `request_id` | Unique UUID for tracing requests across the gateway |
| `model` | Model name/ID used for the request |
| `provider` | Which provider handled the request (openai, anthropic, google) |
| `gateway_version` | Aura gateway version |
| `latency_ms` | Total request latency in milliseconds |

## Agentic Metadata

The `agentic` object provides insights for agent workflows:

| Field | Type | Description |
|-------|------|-------------|
| `output_items_count` | number | Total items in output (messages, tool calls, etc.) |
| `has_tool_calls` | boolean | Whether response contains function/tool calls |
| `tool_calls_count` | number | Number of tool calls (if any) |
| `tools_used` | string[] | Names of tools that were called |
| `requires_action` | boolean | Whether tool calls need execution |
| `has_reasoning` | boolean | Whether response includes reasoning items |
| `reasoning_tokens` | number | Tokens used for model reasoning (if applicable) |
| `incomplete_reason` | string | Why response was incomplete (if applicable) |

## Use Cases for Agentic Metadata

### Agent Loop Detection
```typescript
if (response.metadata.aura.agentic.requires_action) {
  // Execute pending tool calls and continue the loop
  const toolResults = await executeTools(response.output);
  response = await continueConversation(toolResults);
}
```

### Reasoning Model Tracking
```typescript
// Track reasoning token usage for o1/o3 models
if (response.metadata.aura.agentic.reasoning_tokens) {
  console.log(`Reasoning tokens: ${response.metadata.aura.agentic.reasoning_tokens}`);
}
```

### Tool Usage Analytics
```typescript
// Track which tools are used most
const toolsUsed = response.metadata.aura.agentic.tools_used;
analytics.track('tool_usage', { tools: toolsUsed });
```

## Pricing Data

Aura includes up-to-date pricing for all supported models. Prices are per 1 million tokens in USD.

*Last updated: January 2027 (catalog refresh 2027-01-01)*

### OpenAI Models

| Model | Input | Output | Cached Input |
|-------|-------|--------|--------------|
| gpt-6.3-astra | $8.00 | $40.00 | $0.40 |
| gpt-6.2-astra | $8.00 | $40.00 | $0.40 |
| gpt-6.2-sol | $2.00 | $10.00 | $0.10 |
| gpt-6.1-terra | $1.00 | $5.00 | $0.05 |
| gpt-6.1-sol | $2.00 | $10.00 | $0.10 |
| gpt-6-sol | $2.00 | $10.00 | $0.20 |
| gpt-6-luna | $0.10 | $0.50 | $0.01 |
| gpt-6-astra | $10.00 | $50.00 | $1.00 |
| gpt-5.6-sol | $4.00 | $20.00 | $0.40 |
| gpt-5.6-terra | $2.00 | $12.00 | $0.20 |
| gpt-5.6-luna | $0.20 | $1.20 | $0.02 |
| gpt-5.5-pro | $30.00 | $180.00 | — |
| gpt-5.5 | $5.00 | $30.00 | $0.50 |
| gpt-5.4 | $2.50 | $15.00 | $0.25 |
| gpt-5.4-mini | $0.75 | $4.50 | $0.075 |
| gpt-5.4-nano | $0.20 | $1.25 | $0.02 |
| gpt-5.2 | $5.00 | $20.00 | $1.25 |
| gpt-5 | $5.00 | $20.00 | $1.25 |
| gpt-5-mini | $0.50 | $2.00 | $0.125 |
| gpt-4o | $2.50 | $10.00 | $1.25 |
| gpt-4o-mini | $0.15 | $0.60 | $0.075 |
| o1 | $15.00 | $60.00 | $7.50 |
| o3-mini | $1.10 | $4.40 | $0.55 |

### Anthropic Models

| Model | Input | Output | Cached Input |
|-------|-------|--------|--------------|
| claude-fable-5-2 | $8.00 | $40.00 | $0.20 |
| claude-fable-5-1 | $10.00 | $50.00 | $0.25 |
| claude-fable-5 | $10.00 | $50.00 | $1.00 |
| claude-opus-5-6 | $4.00 | $20.00 | $0.20 |
| claude-sonnet-5-6 | $2.00 | $10.00 | $0.10 |
| claude-opus-5-5 | $4.00 | $20.00 | $0.20 |
| claude-sonnet-5-5 | $2.00 | $10.00 | $0.10 |
| claude-haiku-5-5 | $0.10 | $0.50 | $0.01 |
| claude-opus-5 | $5.00 | $25.00 | $0.50 |
| claude-sonnet-5 | $2.00 | $10.00 | $0.20 |
| claude-opus-4-8 | $5.00 | $25.00 | $0.50 |
| claude-opus-4-7 | $5.00 | $25.00 | $0.50 |
| claude-opus-4-6 | $5.00 | $25.00 | $0.50 |
| claude-sonnet-4-6 | $3.00 | $15.00 | $0.30 |
| claude-opus-4-5 | $15.00 | $75.00 | $1.50 |
| claude-sonnet-4-5 | $3.00 | $15.00 | $0.30 |
| claude-haiku-4-5 | $1.00 | $5.00 | $0.10 |
| claude-3-5-haiku | $0.80 | $4.00 | $0.08 |

### Google Models

Gemini 4 Carbon and Argon moved from introductory to standard pricing on 2026-12-01; Google routes Argon requests to Carbon from 2026-12-15. Gemini 3.6 / 3.7 / 3.8 Flash moved from introductory ($0.75 / $3.75) to standard pricing on 2027-01-01.

| Model | Input | Output | Cached Input |
|-------|-------|--------|--------------|
| gemini-helium | $1.50 | $7.50 | $0.075 |
| gemini-4-neon | $3.00 | $15.00 | $0.15 |
| gemini-4-carbon | $4.00 | $20.00 | $0.20 |
| gemini-4-hydrogen | $1.50 | $7.50 | $0.075 |
| gemini-4-argon | $4.00 | $20.00 | $0.20 |
| gemini-3.8-flash | $1.50 | $7.50 | $0.15 |
| gemini-3.7-flash | $1.50 | $7.50 | $0.15 |
| gemini-3.6-flash | $1.50 | $7.50 | $0.15 |
| gemini-3.5-flash | $0.20 | $0.80 | $0.05 |
| gemini-3.5-flash-lite | $0.30 | $2.50 | $0.03 |
| gemini-3.1-pro-preview | $2.50 | $10.00 | $0.625 |
| gemini-3-flash-preview | $0.15 | $0.60 | $0.0375 |
| gemini-2.5-pro | $1.25 | $10.00 | $0.3125 |
| gemini-2.5-flash | $0.30 | $2.50 | $0.075 |
| gemini-2.0-flash | $0.10 | $0.40 | $0.025 |

### Mistral, Together AI and Fireworks AI Models

Newest additions only; `crates/aura-core/src/cost.rs` has the full list. Mistral 5 Flash and Nano are in public preview, so their rates may change.

| Model | Input | Output | Cached Input |
|-------|-------|--------|--------------|
| mistral-5-flash | $0.21 | $0.60 | $0.025 |
| mistral-5-nano | $0.105 | $0.30 | $0.0125 |
| deepseek-ai/DeepSeek-V4.1-Flash-1214 | $0.24 | $0.96 | $0.0048 |
| stepfun-ai/Step-5 | $1.00 | $2.70 | $0.10 |
| tencent/Hy4 | $0.834 | $2.501 | $0.042 |
| accounts/fireworks/models/ultramarine-1p5-flash | $0.30 | $1.00 | $0.03 |
| accounts/fireworks/models/kimi-k3p2-flash | $0.30 | $1.20 | $0.006 |
| accounts/fireworks/models/glm-5p4 | $1.40 | $4.40 | $0.26 |
| accounts/fireworks/models/minimax-m4 | $0.80 | $3.10 | $0.05 |
| accounts/fireworks/models/deepseek-v4p1-flash-1214 | $0.15 | $0.60 | $0.003 |
| accounts/fireworks/models/qwen4-max | $1.50 | $4.50 | $0.075 |
| accounts/fireworks/models/hy4-flash | $0.07 | $0.281 | $0.003 |

## Cost Calculation

`input_tokens` is always the **whole prompt**. `cached_tokens` is the subset of
it that the provider served from its prompt cache, so the two are never added
together:

```
cost = ((input_tokens - cached_tokens) / 1M) * input_price
     + (cached_tokens / 1M) * cached_price   (input_price if the model has no cached price)
     + (output_tokens / 1M) * output_price
     + (reasoning_tokens / 1M) * reasoning_price  (if applicable)
```

### Prompt caching

The gateway maximises provider cache hits automatically:

| Provider | What the gateway sends | Where hits are read from |
|---|---|---|
| Anthropic | `cache_control` on the last system block (or the last tool when there is no system prompt) plus top-level automatic caching for the conversation tail | `cache_read_input_tokens` / `cache_creation_input_tokens` |
| Bedrock (Claude) | Explicit `cache_control` on the system block (or last tool) and on the last message block | same as Anthropic |
| OpenAI | A stable `prompt_cache_key` derived from model + system prompt + tools (+ `user`) | `usage.prompt_tokens_details.cached_tokens` |
| Gemini | Nothing — implicit caching is automatic | `usageMetadata.cachedContentTokenCount` |
| Fireworks / Together / Mistral | Nothing | `usage.prompt_tokens_details.cached_tokens` when reported |

For Anthropic and Bedrock, `input_tokens` = uncached + cache-written + cache-read
tokens. Cache writes are billed at the normal input price; Anthropic charges
1.25x for 5-minute cache writes, so the first request of a newly cached prefix
is slightly under-estimated.

Prompts below the provider's minimum cacheable length (for example 512 tokens
on Claude 5.x models, 1,024 on OpenAI) are never cached. To get hits, keep the
system prompt and tool list byte-identical between requests and put anything
that changes per request (timestamps, IDs) in the user message.

## Example

For a request using `gpt-5.4-nano` with:
- 1,000 input tokens
- 500 output tokens

```
cost = (1000 / 1,000,000) * $0.15 + (500 / 1,000,000) * $0.60
     = $0.00015 + $0.0003
     = $0.00045
```

## Client-Side Fallback

If you're using the Aura chat client, it includes a fallback pricing module. When the gateway provides `cost_usd`, it's used directly. Otherwise, cost is calculated client-side:

```typescript
// Prefers server-provided cost, falls back to client calculation
const cost = response.usage.cost_usd ?? calculateCost(
  model,
  response.usage.input_tokens,
  response.usage.output_tokens
);
```

## Aggregating Costs

To track costs over time, you can:

1. **Log responses**: Store the `usage` object from each response
2. **Sum costs**: Add up `cost_usd` values
3. **Group by model/provider**: Use the `metadata.aura.provider` field

Example aggregation query (pseudo-SQL):

```sql
SELECT
  DATE(created_at) as date,
  metadata->'aura'->>'provider' as provider,
  model,
  SUM(usage->>'cost_usd')::float as total_cost,
  SUM(usage->>'input_tokens')::int as total_input_tokens,
  SUM(usage->>'output_tokens')::int as total_output_tokens
FROM responses
GROUP BY date, provider, model
ORDER BY date DESC;
```

## Custom Pricing

If you have negotiated pricing or need to override defaults, you can configure custom pricing in the gateway:

```rust
use aura_core::{CostCalculator, ModelPricing};

let mut calculator = CostCalculator::new();
calculator.set_pricing(
    "gpt-5.4-mini",
    ModelPricing::new(2.00, 8.00)  // Custom rates
);
```

## Unknown Models

For models not in the pricing database, `cost_usd` will be `null`. The response still includes token counts for your own calculations.

```json
{
  "usage": {
    "input_tokens": 100,
    "output_tokens": 50,
    "total_tokens": 150,
    "cost_usd": null
  }
}
```
