// Model pricing per million tokens (USD).
//
// Source of truth is the gateway's pricing DB, exposed at GET /api/pricing
// (populated by the weekly scraper). `loadLivePricing()` fetches it once at
// startup and overlays it on top of the hardcoded FALLBACK_PRICING below.
// The fallback exists so the playground still costs conversations when the
// API is unreachable (local `vite dev`) or before the fetch resolves —
// `calculateCost` stays synchronous for its many call sites.

export interface ModelPricing {
  inputPerMillion: number
  outputPerMillion: number
}

// Hardcoded reference prices — fallback only. Kept current-ish by hand; the
// live values from /api/pricing take precedence once loaded.
export const FALLBACK_PRICING: Record<string, ModelPricing> = {
  // OpenAI — 2026 lineup (refreshed 2026-12-15). 'gpt-5.6' is OpenAI's
  // alias for GPT-5.6 Sol.
  'gpt-6.3-astra': { inputPerMillion: 8.00, outputPerMillion: 40.00 },
  'gpt-6.2-astra': { inputPerMillion: 8.00, outputPerMillion: 40.00 },
  'gpt-6.2-sol': { inputPerMillion: 2.00, outputPerMillion: 10.00 },
  'gpt-6.1-terra': { inputPerMillion: 1.00, outputPerMillion: 5.00 },
  'gpt-6.1-sol': { inputPerMillion: 2.00, outputPerMillion: 10.00 },
  'gpt-6-sol': { inputPerMillion: 2.00, outputPerMillion: 10.00 },
  'gpt-6-luna': { inputPerMillion: 0.10, outputPerMillion: 0.50 },
  'gpt-6-astra': { inputPerMillion: 10.00, outputPerMillion: 50.00 },
  'gpt-5.6-sol': { inputPerMillion: 4.00, outputPerMillion: 20.00 },
  'gpt-5.6': { inputPerMillion: 4.00, outputPerMillion: 20.00 },
  'gpt-5.6-terra': { inputPerMillion: 2.00, outputPerMillion: 12.00 },
  'gpt-5.6-luna': { inputPerMillion: 0.20, outputPerMillion: 1.20 },
  'gpt-5.5-pro': { inputPerMillion: 30.00, outputPerMillion: 180.00 },
  'gpt-5.5': { inputPerMillion: 5.00, outputPerMillion: 30.00 },
  'gpt-5.4': { inputPerMillion: 2.50, outputPerMillion: 15.00 },
  'gpt-5.4-mini': { inputPerMillion: 0.75, outputPerMillion: 4.50 },
  'gpt-5.4-nano': { inputPerMillion: 0.20, outputPerMillion: 1.25 },
  'gpt-5.2': { inputPerMillion: 6.00, outputPerMillion: 24.00 },
  'gpt-5': { inputPerMillion: 5.00, outputPerMillion: 20.00 },
  'gpt-5-mini': { inputPerMillion: 0.30, outputPerMillion: 1.20 },
  'gpt-4o': { inputPerMillion: 2.50, outputPerMillion: 10.00 },
  'gpt-4o-mini': { inputPerMillion: 0.15, outputPerMillion: 0.60 },
  'gpt-4-turbo': { inputPerMillion: 10.00, outputPerMillion: 30.00 },
  'gpt-3.5-turbo': { inputPerMillion: 0.50, outputPerMillion: 1.50 },

  // Anthropic — 2026 lineup (refreshed 2027-01-01)
  'claude-fable-5-2': { inputPerMillion: 8.00, outputPerMillion: 40.00 },
  'claude-fable-5-1': { inputPerMillion: 10.00, outputPerMillion: 50.00 },
  'claude-fable-5': { inputPerMillion: 10.00, outputPerMillion: 50.00 },
  'claude-opus-5-6': { inputPerMillion: 4.00, outputPerMillion: 20.00 },
  'claude-sonnet-5-6': { inputPerMillion: 2.00, outputPerMillion: 10.00 },
  'claude-opus-5-5': { inputPerMillion: 4.00, outputPerMillion: 20.00 },
  'claude-sonnet-5-5': { inputPerMillion: 2.00, outputPerMillion: 10.00 },
  'claude-haiku-5-5': { inputPerMillion: 0.10, outputPerMillion: 0.50 },
  'claude-opus-5': { inputPerMillion: 5.00, outputPerMillion: 25.00 },
  'claude-sonnet-5': { inputPerMillion: 2.00, outputPerMillion: 10.00 },
  'claude-opus-4-8': { inputPerMillion: 5.00, outputPerMillion: 25.00 },
  'claude-opus-4-7': { inputPerMillion: 5.00, outputPerMillion: 25.00 },
  'claude-opus-4-6': { inputPerMillion: 5.00, outputPerMillion: 25.00 },
  'claude-sonnet-4-6': { inputPerMillion: 3.00, outputPerMillion: 15.00 },
  'claude-opus-4-5-20251101': { inputPerMillion: 15.00, outputPerMillion: 75.00 },
  'claude-sonnet-4-20250514': { inputPerMillion: 3.00, outputPerMillion: 15.00 },
  'claude-haiku-4-5-20251001': { inputPerMillion: 0.80, outputPerMillion: 4.00 },
  // Legacy id, kept so older conversations don't show $NaN. Anthropic
  // no longer serves this model; the playground default switched to
  // claude-haiku-4-5-20251001.
  'claude-3-5-haiku-20241022': { inputPerMillion: 0.80, outputPerMillion: 4.00 },

  // Google — ids match Google's models.list (verified 2026-05-22).
  // Approximate $/MTok numbers from the public pricing page; refresh
  // when Google publishes 3.x GA pricing.
  // 3.6/3.7/3.8 Flash: introductory price ended 2026-12-31; standard
  // $1.50 / $7.50 from 2027-01-01. Gemini Helium (GA 2026-12-18) is the same.
  // Gemini 4 Argon / Carbon: introductory price ended 2026-11-30; standard
  // $4 / $20 from 2026-12-01. Google routes Argon to Carbon from 2026-12-15.
  // Gemini 4 Neon (2026-11-18) and Hydrogen (GA 2026-11-12): no scheduled
  // price change reported.
  'gemini-helium': { inputPerMillion: 1.50, outputPerMillion: 7.50 },
  'gemini-4-neon': { inputPerMillion: 3.00, outputPerMillion: 15.00 },
  'gemini-4-carbon': { inputPerMillion: 4.00, outputPerMillion: 20.00 },
  'gemini-4-hydrogen': { inputPerMillion: 1.50, outputPerMillion: 7.50 },
  'gemini-4-argon': { inputPerMillion: 4.00, outputPerMillion: 20.00 },
  'gemini-3.8-flash': { inputPerMillion: 1.50, outputPerMillion: 7.50 },
  'gemini-3.7-flash': { inputPerMillion: 1.50, outputPerMillion: 7.50 },
  'gemini-3.6-flash': { inputPerMillion: 1.50, outputPerMillion: 7.50 },
  'gemini-3.5-flash': { inputPerMillion: 0.20, outputPerMillion: 0.80 },
  'gemini-3.5-flash-lite': { inputPerMillion: 0.30, outputPerMillion: 2.50 },
  'gemini-3.1-flash-lite': { inputPerMillion: 0.075, outputPerMillion: 0.30 },
  'gemini-3-pro-preview': { inputPerMillion: 1.50, outputPerMillion: 6.00 },
  'gemini-3-flash-preview': { inputPerMillion: 0.15, outputPerMillion: 0.60 },
  'gemini-2.5-pro': { inputPerMillion: 1.25, outputPerMillion: 5.00 },
  'gemini-2.5-flash': { inputPerMillion: 0.075, outputPerMillion: 0.30 },
  'gemini-2.0-flash': { inputPerMillion: 0.075, outputPerMillion: 0.30 },

  // Mistral AI and Together AI — models added in the 2027-01-01 refresh.
  'mistral-5-flash': { inputPerMillion: 0.21, outputPerMillion: 0.60 },
  'mistral-5-nano': { inputPerMillion: 0.105, outputPerMillion: 0.30 },
  'deepseek-ai/DeepSeek-V4.1-Flash-1214': { inputPerMillion: 0.24, outputPerMillion: 0.96 },
  'stepfun-ai/Step-5': { inputPerMillion: 1.00, outputPerMillion: 2.70 },
  'tencent/Hy4': { inputPerMillion: 0.834, outputPerMillion: 2.501 },

  // Fireworks AI — serverless open-weight catalog (captured 2026-06-28; newest
  // rows 2027-01-01).
  // Model IDs are namespaced as accounts/fireworks/models/<slug>; kept in
  // sync with cost.rs seed prices. Live values from /api/pricing win.
  'accounts/fireworks/models/ultramarine-1p5-flash': { inputPerMillion: 0.30, outputPerMillion: 1.00 },
  'accounts/fireworks/models/kimi-k3p2-flash': { inputPerMillion: 0.30, outputPerMillion: 1.20 },
  'accounts/fireworks/models/glm-5p4': { inputPerMillion: 1.40, outputPerMillion: 4.40 },
  'accounts/fireworks/models/minimax-m4': { inputPerMillion: 0.80, outputPerMillion: 3.10 },
  'accounts/fireworks/models/deepseek-v4p1-flash-1214': { inputPerMillion: 0.15, outputPerMillion: 0.60 },
  'accounts/fireworks/models/qwen4-max': { inputPerMillion: 1.50, outputPerMillion: 4.50 },
  'accounts/fireworks/models/hy4-flash': { inputPerMillion: 0.07, outputPerMillion: 0.281 },
  'accounts/fireworks/models/deepseek-v4p1-flash-1017': { inputPerMillion: 0.30, outputPerMillion: 1.20 },
  'accounts/fireworks/models/glm-5p2': { inputPerMillion: 1.40, outputPerMillion: 4.40 },
  'accounts/fireworks/models/kimi-k2p6': { inputPerMillion: 1.20, outputPerMillion: 4.50 },
  'accounts/fireworks/models/deepseek-v4-pro': { inputPerMillion: 2.10, outputPerMillion: 4.40 },
  'accounts/fireworks/models/qwen3p6-plus': { inputPerMillion: 0.50, outputPerMillion: 3.00 },
  'accounts/fireworks/models/gpt-oss-120b': { inputPerMillion: 0.15, outputPerMillion: 0.60 },
  'accounts/fireworks/models/gpt-oss-20b': { inputPerMillion: 0.05, outputPerMillion: 0.20 },
}

// Live prices fetched from the gateway pricing DB. Overlaid on the fallback.
const livePricing: Record<string, ModelPricing> = {}

/**
 * Back-compat export. Returns the merged live-over-fallback view at call
 * time, so anything reading the whole table gets the freshest data.
 */
export function getModelPricing(): Record<string, ModelPricing> {
  return { ...FALLBACK_PRICING, ...livePricing }
}

interface PricingApiResponse {
  providers: {
    models: {
      model_id: string
      input_per_million: number
      output_per_million: number
    }[]
  }[]
}

let pricingLoaded: Promise<void> | null = null

/**
 * Fetch live prices from GET /api/pricing and overlay them on the fallback.
 * Idempotent — safe to call from app startup; failures are swallowed so the
 * playground falls back to the hardcoded table. Returns the same promise on
 * repeat calls.
 */
export function loadLivePricing(): Promise<void> {
  if (pricingLoaded) return pricingLoaded
  pricingLoaded = fetch('/api/pricing', { headers: { accept: 'application/json' } })
    .then((res) =>
      res.ok ? res.json() : Promise.reject(new Error(`HTTP ${res.status}`)),
    )
    .then((json: PricingApiResponse) => {
      for (const provider of json.providers) {
        for (const m of provider.models) {
          livePricing[m.model_id] = {
            inputPerMillion: m.input_per_million,
            outputPerMillion: m.output_per_million,
          }
        }
      }
    })
    .catch(() => {
      // Keep fallback prices; nothing to do.
    })
  return pricingLoaded
}

// Kick off the live-price fetch at module load (browser only). calculateCost
// uses whatever is available now; values sharpen once this resolves.
if (typeof window !== 'undefined') {
  void loadLivePricing()
}

// Calculate cost for a given model and token counts. Prefers live prices,
// then the hardcoded fallback, then 0 for unknown models.
export function calculateCost(
  model: string,
  inputTokens: number,
  outputTokens: number
): number {
  const pricing = livePricing[model] ?? FALLBACK_PRICING[model]
  if (!pricing) {
    return 0
  }

  const inputCost = (inputTokens / 1_000_000) * pricing.inputPerMillion
  const outputCost = (outputTokens / 1_000_000) * pricing.outputPerMillion

  return inputCost + outputCost
}
