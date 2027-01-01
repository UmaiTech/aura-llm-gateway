// Agent configuration and tool definitions for the chat playground
// Uses the Aura Gateway as the API base

import type { Tool } from './types'

// Built-in tools that the agent can use
export const BUILT_IN_TOOLS: Tool[] = [
  {
    type: 'function',
    name: 'get_current_time',
    description: 'Get the current date and time in a specified timezone',
    parameters: {
      type: 'object',
      properties: {
        timezone: {
          type: 'string',
          description: 'The timezone to get the time for (e.g., "America/New_York", "Europe/London", "UTC")',
        },
      },
      required: [],
    },
  },
  {
    type: 'function',
    name: 'calculate',
    description: 'Perform mathematical calculations. Supports basic arithmetic, percentages, and common math functions.',
    parameters: {
      type: 'object',
      properties: {
        expression: {
          type: 'string',
          description: 'The mathematical expression to evaluate (e.g., "2 + 2", "15% of 200", "sqrt(16)")',
        },
      },
      required: ['expression'],
    },
  },
  {
    type: 'function',
    name: 'web_search',
    description: 'Search the web for information on a given topic. Returns relevant search results.',
    parameters: {
      type: 'object',
      properties: {
        query: {
          type: 'string',
          description: 'The search query',
        },
        num_results: {
          type: 'number',
          description: 'Number of results to return (default: 5, max: 10)',
        },
      },
      required: ['query'],
    },
  },
  {
    type: 'function',
    name: 'get_weather',
    description: 'Get current weather information for a location',
    parameters: {
      type: 'object',
      properties: {
        location: {
          type: 'string',
          description: 'The city or location to get weather for (e.g., "San Francisco, CA")',
        },
        units: {
          type: 'string',
          enum: ['celsius', 'fahrenheit'],
          description: 'Temperature units (default: celsius)',
        },
      },
      required: ['location'],
    },
  },
]

// Tavily API configuration
const TAVILY_API_KEY = import.meta.env.VITE_TAVILY_API_KEY || ''
const TAVILY_API_URL = 'https://api.tavily.com/search'

interface TavilySearchResult {
  title: string
  url: string
  content: string
  score: number
}

interface TavilyResponse {
  results: TavilySearchResult[]
  query: string
  answer?: string
}

// Web search using Tavily API
async function tavilySearch(
  query: string,
  numResults: number = 5
): Promise<{ results: Array<{ title: string; url: string; snippet: string }>; answer?: string }> {
  if (!TAVILY_API_KEY) {
    // Return simulated results if no API key
    return {
      results: [
        {
          title: `Search result for "${query}"`,
          url: `https://example.com/search?q=${encodeURIComponent(query)}`,
          snippet: `Simulated result. Set VITE_TAVILY_API_KEY to enable real web search.`,
        },
      ],
    }
  }

  try {
    const response = await fetch(TAVILY_API_URL, {
      method: 'POST',
      headers: {
        'Content-Type': 'application/json',
      },
      body: JSON.stringify({
        api_key: TAVILY_API_KEY,
        query,
        max_results: numResults,
        search_depth: 'basic',
        include_answer: true,
        include_raw_content: false,
      }),
    })

    if (!response.ok) {
      throw new Error(`Tavily API error: ${response.status}`)
    }

    const data: TavilyResponse = await response.json()

    return {
      results: data.results.map((r) => ({
        title: r.title,
        url: r.url,
        snippet: r.content,
      })),
      answer: data.answer,
    }
  } catch (error) {
    console.error('Tavily search failed:', error)
    return {
      results: [
        {
          title: 'Search failed',
          url: '',
          snippet: `Failed to search: ${error instanceof Error ? error.message : 'Unknown error'}`,
        },
      ],
    }
  }
}

// Tool execution handlers
export async function executeTool(
  name: string,
  args: Record<string, unknown>
): Promise<string> {
  switch (name) {
    case 'get_current_time': {
      const timezone = (args.timezone as string) || 'UTC'
      try {
        const now = new Date()
        const formatted = now.toLocaleString('en-US', {
          timeZone: timezone,
          dateStyle: 'full',
          timeStyle: 'long',
        })
        return JSON.stringify({ timezone, datetime: formatted })
      } catch {
        return JSON.stringify({ error: `Invalid timezone: ${timezone}` })
      }
    }

    case 'calculate': {
      const expression = args.expression as string
      try {
        // Safe math evaluation (very basic)
        const sanitized = expression
          .replace(/[^0-9+\-*/().%\s]/g, '')
          .replace(/(\d+)%\s*of\s*(\d+)/gi, '($1/100)*$2')
          .replace(/sqrt\(([^)]+)\)/gi, 'Math.sqrt($1)')
          .replace(/pow\(([^,]+),([^)]+)\)/gi, 'Math.pow($1,$2)')

        // eslint-disable-next-line no-eval
        const result = eval(sanitized)
        return JSON.stringify({ expression, result })
      } catch {
        return JSON.stringify({ error: `Could not evaluate: ${expression}` })
      }
    }

    case 'web_search': {
      const query = args.query as string
      const numResults = Math.min((args.num_results as number) || 5, 10)

      const searchResults = await tavilySearch(query, numResults)

      return JSON.stringify({
        query,
        results: searchResults.results,
        answer: searchResults.answer,
      })
    }

    case 'get_weather': {
      const location = args.location as string
      const units = (args.units as string) || 'celsius'

      // Simulated weather data
      // TODO: Integrate with a real weather API (OpenWeatherMap, WeatherAPI, etc.)
      const temp = units === 'fahrenheit' ? 72 : 22
      const weather = {
        location,
        temperature: temp,
        units,
        condition: 'Partly cloudy',
        humidity: 65,
        wind: '10 mph NW',
        forecast: 'Clear skies expected later today',
        note: 'This is simulated data. Connect to a real weather API for production.',
      }

      return JSON.stringify(weather)
    }

    default:
      return JSON.stringify({ error: `Unknown tool: ${name}` })
  }
}

// Agent system prompts
export const AGENT_SYSTEM_PROMPTS = {
  default: `You are a helpful AI assistant with access to tools. Use the available tools when they would help answer the user's question. Always explain what you're doing and provide clear, helpful responses.`,

  researcher: `You are a research assistant with access to web search and other tools. When asked about current events, facts, or topics you're unsure about, use the web_search tool to find accurate information. Always cite your sources.`,

  calculator: `You are a math assistant with access to calculation tools. Help users with mathematical problems by breaking them down step by step and using the calculate tool for computations.`,

  assistant: `You are a general-purpose assistant with access to various tools including time, weather, search, and calculations. Use these tools proactively when they would help answer the user's questions. Be concise but thorough.`,
}

// Available models for the playground UI.
//
// `tier` controls who can pick the model:
//   - 'free' (default): anyone signed in can use it within the free quota
//     (5 rpm, 50K tokens/month).
//   - 'beta': locked behind the managed-service beta. The picker badges
//     the row and clicking it routes to the join-the-beta CTA instead
//     of selecting it.
//
// Rule of thumb for free-tier: small/fast/cheap models from each provider
// so the playground is a useful demo without burning the free quota in
// two requests. Frontier models (Fable/Opus/Sonnet 5, Opus/Sonnet 4.6+,
// GPT-6/5.6/5.4+, Gemini 3.x Flash/Pro, Mistral Large) are beta-gated.
// Catalog last refreshed 2027-01-01.
import type { Model } from './types'

export const AVAILABLE_MODELS: Model[] = [
  // Aura — gateway aliases. The gateway scores each request's complexity,
  // maps it to a tier, applies constraints and picks an eligible model in
  // that tier; the response reports the concrete model and
  // metadata.aura.routing explains why. Used until the gateway's runtime
  // catalog (GET /v1/models, lib/catalog.ts) answers, which then decides
  // which aliases are offered.
  // Free: only free-tier models can be reached through it on the hosted
  // playground once per-org tier lists land, and the gateway prices the
  // actual model that answered.
  { id: 'auto', name: 'Auto · balanced', provider: 'aura', tier: 'free', mode: 'balanced', description: 'Neutral: scores complexity, picks a tier, then an eligible model in it' },
  { id: 'auto:cost', name: 'Auto · cost', provider: 'aura', tier: 'free', mode: 'cost', description: 'Shifts the score toward cheaper tiers; hard requests still move up' },
  { id: 'auto:quality', name: 'Auto · quality', provider: 'aura', tier: 'free', mode: 'quality', description: 'Shifts the score toward stronger tiers for borderline requests' },

  // OpenAI — frontier locked, mini/nano/Luna free
  { id: 'gpt-6.3-astra', name: 'GPT-6.3 Astra', provider: 'openai', tier: 'beta' },
  { id: 'gpt-6.2-astra', name: 'GPT-6.2 Astra', provider: 'openai', tier: 'beta' },
  { id: 'gpt-6.2-sol', name: 'GPT-6.2 Sol', provider: 'openai', tier: 'beta' },
  { id: 'gpt-6.1-terra', name: 'GPT-6.1 Terra', provider: 'openai', tier: 'beta' },
  { id: 'gpt-6.1-sol', name: 'GPT-6.1 Sol', provider: 'openai', tier: 'beta' },
  { id: 'gpt-6-sol', name: 'GPT-6 Sol', provider: 'openai', tier: 'beta' },
  { id: 'gpt-6-luna', name: 'GPT-6 Luna', provider: 'openai', tier: 'free' },
  { id: 'gpt-6-astra', name: 'GPT-6 Astra', provider: 'openai', tier: 'beta' },
  { id: 'gpt-5.6-sol', name: 'GPT-5.6 Sol', provider: 'openai', tier: 'beta' },
  { id: 'gpt-5.6-terra', name: 'GPT-5.6 Terra', provider: 'openai', tier: 'beta' },
  { id: 'gpt-5.6-luna', name: 'GPT-5.6 Luna', provider: 'openai', tier: 'free' },
  { id: 'gpt-5.5-pro', name: 'GPT-5.5 Pro', provider: 'openai', tier: 'beta' },
  { id: 'gpt-5.5', name: 'GPT-5.5', provider: 'openai', tier: 'beta' },
  { id: 'gpt-5.4', name: 'GPT-5.4', provider: 'openai', tier: 'beta' },
  { id: 'gpt-5.4-mini', name: 'GPT-5.4 Mini', provider: 'openai', tier: 'free' },
  { id: 'gpt-5.4-nano', name: 'GPT-5.4 Nano', provider: 'openai', tier: 'free' },
  { id: 'gpt-5.2', name: 'GPT-5.2', provider: 'openai', tier: 'beta' },
  { id: 'gpt-5', name: 'GPT-5', provider: 'openai', tier: 'beta' },
  { id: 'gpt-5-mini', name: 'GPT-5 Mini', provider: 'openai', tier: 'free' },
  { id: 'gpt-4o', name: 'GPT-4o', provider: 'openai', tier: 'free' },
  { id: 'gpt-4o-mini', name: 'GPT-4o Mini', provider: 'openai', tier: 'free' },
  { id: 'gpt-4-turbo', name: 'GPT-4 Turbo', provider: 'openai', tier: 'beta' },
  { id: 'gpt-3.5-turbo', name: 'GPT-3.5 Turbo', provider: 'openai', tier: 'free' },

  // Anthropic — Opus/Sonnet locked, Haiku 4.5 free.
  // Note: dropped `claude-3-5-haiku-20241022` — Anthropic returns
  // "model not found" for that id now (deprecated upstream). The
  // gateway still lists it in SUPPORTED_MODELS for backwards-compat
  // but the upstream call fails. Haiku 4.5 is the current cheap
  // Anthropic model.
  { id: 'claude-fable-5-2', name: 'Claude Fable 5.2', provider: 'anthropic', tier: 'beta' },
  { id: 'claude-fable-5-1', name: 'Claude Fable 5.1', provider: 'anthropic', tier: 'beta' },
  { id: 'claude-opus-5-6', name: 'Claude Opus 5.6', provider: 'anthropic', tier: 'beta' },
  { id: 'claude-sonnet-5-6', name: 'Claude Sonnet 5.6', provider: 'anthropic', tier: 'beta' },
  { id: 'claude-opus-5-5', name: 'Claude Opus 5.5', provider: 'anthropic', tier: 'beta' },
  { id: 'claude-sonnet-5-5', name: 'Claude Sonnet 5.5', provider: 'anthropic', tier: 'beta' },
  { id: 'claude-haiku-5-5', name: 'Claude Haiku 5.5', provider: 'anthropic', tier: 'free' },
  { id: 'claude-opus-5', name: 'Claude Opus 5', provider: 'anthropic', tier: 'beta' },
  { id: 'claude-sonnet-5', name: 'Claude Sonnet 5', provider: 'anthropic', tier: 'beta' },
  { id: 'claude-opus-4-8', name: 'Claude Opus 4.8', provider: 'anthropic', tier: 'beta' },
  { id: 'claude-opus-4-7', name: 'Claude Opus 4.7', provider: 'anthropic', tier: 'beta' },
  { id: 'claude-opus-4-6', name: 'Claude Opus 4.6', provider: 'anthropic', tier: 'beta' },
  { id: 'claude-sonnet-4-6', name: 'Claude Sonnet 4.6', provider: 'anthropic', tier: 'beta' },
  { id: 'claude-opus-4-5-20251101', name: 'Claude Opus 4.5', provider: 'anthropic', tier: 'beta' },
  { id: 'claude-sonnet-4-20250514', name: 'Claude Sonnet 4', provider: 'anthropic', tier: 'beta' },
  { id: 'claude-haiku-4-5-20251001', name: 'Claude Haiku 4.5', provider: 'anthropic', tier: 'free' },

  // Google — names verified against Google's models.list endpoint at
  //   https://generativelanguage.googleapis.com/v1beta/models
  // on 2026-05-22. The previously-shipped 'gemini-3-pro' and
  // 'gemini-3-flash' ids were Aura-internal hallucinations — Google
  // serves these as -preview variants. Mismatched ids surfaced as
  //   "Model not found: models/gemini-3-flash is not found for API
  //    version v1beta"
  // when sending requests. See /v1/models against the gateway for
  // the canonical list at any time.
  // 3.8 / 3.7 / 3.6 Flash and 3.5 Flash-Lite added 2026-09-07 from Google's
  // model docs (GA 2026-09-02 / 08-13 / 07-21).
  { id: 'gemini-helium', name: 'Gemini Helium', provider: 'google', tier: 'beta' },
  { id: 'gemini-4-neon', name: 'Gemini 4 Neon', provider: 'google', tier: 'beta' },
  { id: 'gemini-4-carbon', name: 'Gemini 4 Carbon', provider: 'google', tier: 'beta' },
  { id: 'gemini-4-hydrogen', name: 'Gemini 4 Hydrogen', provider: 'google', tier: 'beta' },
  { id: 'gemini-4-argon', name: 'Gemini 4 Argon', provider: 'google', tier: 'beta' },
  { id: 'gemini-3.8-flash', name: 'Gemini 3.8 Flash', provider: 'google', tier: 'beta' },
  { id: 'gemini-3.7-flash', name: 'Gemini 3.7 Flash', provider: 'google', tier: 'beta' },
  { id: 'gemini-3.6-flash', name: 'Gemini 3.6 Flash', provider: 'google', tier: 'beta' },
  { id: 'gemini-3.5-flash', name: 'Gemini 3.5 Flash', provider: 'google', tier: 'beta' },
  { id: 'gemini-3.5-flash-lite', name: 'Gemini 3.5 Flash Lite', provider: 'google', tier: 'free' },
  { id: 'gemini-3.1-flash-lite', name: 'Gemini 3.1 Flash Lite', provider: 'google', tier: 'free' },
  { id: 'gemini-3-pro-preview', name: 'Gemini 3 Pro (preview)', provider: 'google', tier: 'beta' },
  { id: 'gemini-3-flash-preview', name: 'Gemini 3 Flash (preview)', provider: 'google', tier: 'free' },
  { id: 'gemini-2.5-pro', name: 'Gemini 2.5 Pro', provider: 'google', tier: 'beta' },
  { id: 'gemini-2.5-flash', name: 'Gemini 2.5 Flash', provider: 'google', tier: 'free' },
  { id: 'gemini-2.0-flash', name: 'Gemini 2.0 Flash', provider: 'google', tier: 'free' },
]
