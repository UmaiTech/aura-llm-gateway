---
title: "Mistral Provider"
description: "Mistral AI models through Aura Gateway"
---

# Mistral Provider

Aura supports Mistral AI's full model lineup including Mistral 5 Flash and Nano, Mistral Large 4, Mistral Large 2, the Codestral coding model, and the lightweight Ministral edge models. Mistral exposes an OpenAI-compatible API, so streaming and tool calling work transparently.

## Supported Models

### Mistral 5 (public preview — December 2026)
- **mistral-5-flash** — Open-weight MoE (422B total / 24B active) for agentic and coding work, 1M context (released 2026-12-17; versioned id `mistral-5-0-flash`)
- **mistral-5-nano** — Smaller open-weight MoE (95B total / 6.7B active) for high-volume, latency-sensitive work, 1M context (released 2026-12-17; versioned id `mistral-5-0-nano`)

### Flagship
- **mistral-large-4** — Mistral's newest flagship (GA 2026-11-05): ~1T-parameter multimodal MoE, 1M context
- **mistral-large-latest** — Top-tier reasoning, multilingual, 128K context
- **mistral-large-2411** — Pinned Large snapshot. *Legacy: retired by Mistral 2026-05-31.*

### Balanced
- **mistral-medium-latest** — Strong performance at lower cost. *Legacy: Mistral Medium 3.5 is deprecated and retires 2027-04-30 (suggested replacement: mistral-large-4).*
- **mistral-small-latest** — Fast and cheap for high-volume work

### Specialized
- **codestral-latest** — Optimized for code generation and FIM-style completion. *Legacy: retired by Mistral 2026-12-31 with no named replacement.*
- **pixtral-large-latest** — Vision-capable multimodal model. *Legacy: retired by Mistral 2026-05-31.*

### Edge / On-Device
- **ministral-8b-latest** — 8B parameter model for edge deployment
- **ministral-3b-latest** — 3B parameter model, smallest in the lineup

## Model Capabilities

| Feature | Large | Medium | Small | Codestral | Pixtral | Ministral |
|---|---|---|---|---|---|---|
| Text generation | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ |
| Tool / function calling | ✅ | ✅ | ✅ | ✅ | ✅ | ⚠️ |
| Streaming | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ |
| Vision | ❌ | ❌ | ❌ | ❌ | ✅ | ❌ |
| JSON mode | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ |
| Context window | 128K | 128K | 128K | 32K | 128K | 128K |

## Pricing

*Prices per 1M tokens (USD), as of 2026 (Mistral 5 as of 2027-01-01, preview rates; Mistral Large 4 as of 2026-11-15). Cached input: $0.025 for Mistral 5 Flash, $0.0125 for Mistral 5 Nano, $0.07 for Mistral Large 4*

| Model | Input | Output |
|---|---|---|
| mistral-5-flash | $0.21 | $0.60 |
| mistral-5-nano | $0.105 | $0.30 |
| mistral-large-4 | $0.70 | $2.10 |
| mistral-large-latest | $2.00 | $6.00 |
| mistral-medium-latest | $0.40 | $2.00 |
| mistral-small-latest | $0.20 | $0.60 |
| codestral-latest | $0.30 | $0.90 |
| ministral-8b-latest | $0.10 | $0.10 |
| ministral-3b-latest | $0.04 | $0.04 |

Aura automatically computes `cost_usd` per request based on these rates.

## Configuration

Set your Mistral API key in the environment:

```bash
export MISTRAL_API_KEY=...
```

Or in `.env`:

```env
MISTRAL_API_KEY=...
```

Get a key at [console.mistral.ai](https://console.mistral.ai).

## Example Usage

### Basic Completion

```bash
curl -X POST https://api.aura-llm.dev/v1/responses \
  -H "Content-Type: application/json" \
  -d '{
    "model": "mistral-large-latest",
    "input": [
      {"type": "message", "role": "user", "content": "Bonjour!"}
    ]
  }'
```

### Tool Calling

```bash
curl -X POST https://api.aura-llm.dev/v1/responses \
  -H "Content-Type: application/json" \
  -d '{
    "model": "mistral-large-latest",
    "input": [
      {"type": "message", "role": "user", "content": "What is the weather in Paris?"}
    ],
    "tools": [
      {
        "type": "function",
        "name": "get_weather",
        "description": "Get current weather",
        "parameters": {
          "type": "object",
          "properties": { "location": {"type": "string"} },
          "required": ["location"]
        }
      }
    ]
  }'
```

### Code Generation (Codestral)

```bash
curl -X POST https://api.aura-llm.dev/v1/responses \
  -H "Content-Type: application/json" \
  -d '{
    "model": "codestral-latest",
    "input": [
      {"type": "message", "role": "user", "content": "Write a Rust fn that reverses a string."}
    ]
  }'
```

## Limitations

- **Fill-in-the-middle** (`/v1/fim/completions`) is not yet routed through Aura. Use Codestral's standard chat completion endpoint for now. Tracked in [#75](https://github.com/UmaiTech/aura-llm-gateway/issues/75).
- Ministral edge models have weaker tool-calling reliability than the Large/Medium tier.

## Best Practices

1. Default to **mistral-small-latest** for high-volume routing; it's cheap and fast.
2. Use **mistral-large-latest** for agentic workflows that need multi-step tool use.
3. **codestral-latest** is the right pick for code-completion sidecars and IDE-style assistants.
