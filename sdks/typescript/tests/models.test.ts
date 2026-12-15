import { describe, it, expect } from 'vitest'
import { KnownModels, type KnownModel } from '../src/models.js'

describe('KnownModels', () => {
  it('exposes the Fireworks open-weight catalog', () => {
    expect(KnownModels.FIREWORKS_GLM_5P2).toBe('accounts/fireworks/models/glm-5p2')
    // September 2026 catalog refresh
    expect(KnownModels.GPT_6_ASTRA).toBe('gpt-6-astra')
    expect(KnownModels.GPT_5_6_SOL).toBe('gpt-5.6-sol')
    expect(KnownModels.CLAUDE_FABLE_5_1).toBe('claude-fable-5-1')
    expect(KnownModels.CLAUDE_OPUS_5).toBe('claude-opus-5')
    expect(KnownModels.CLAUDE_SONNET_5).toBe('claude-sonnet-5')
    // October 2026 catalog refresh
    expect(KnownModels.GPT_6_1_SOL).toBe('gpt-6.1-sol')
    expect(KnownModels.GPT_6_SOL).toBe('gpt-6-sol')
    expect(KnownModels.GPT_6_LUNA).toBe('gpt-6-luna')
    expect(KnownModels.CLAUDE_OPUS_5_5).toBe('claude-opus-5-5')
    expect(KnownModels.CLAUDE_SONNET_5_5).toBe('claude-sonnet-5-5')
    expect(KnownModels.CLAUDE_HAIKU_5_5).toBe('claude-haiku-5-5')
    expect(KnownModels.GEMINI_3_7_FLASH).toBe('gemini-3.7-flash')
    expect(KnownModels.GEMINI_4_ARGON).toBe('gemini-4-argon')
    expect(KnownModels.GPT_6_1_TERRA).toBe('gpt-6.1-terra')
    expect(KnownModels.CLAUDE_FABLE_5_2).toBe('claude-fable-5-2')
    expect(KnownModels.GEMINI_4_HYDROGEN).toBe('gemini-4-hydrogen')
    expect(KnownModels.FIREWORKS_DEEPSEEK_V4P1_FLASH).toBe('accounts/fireworks/models/deepseek-v4p1-flash-1017')
    // December 2026 catalog refresh
    expect(KnownModels.GPT_6_3_ASTRA).toBe('gpt-6.3-astra')
    expect(KnownModels.GPT_6_2_ASTRA).toBe('gpt-6.2-astra')
    expect(KnownModels.GPT_6_2_SOL).toBe('gpt-6.2-sol')
    expect(KnownModels.GEMINI_4_NEON).toBe('gemini-4-neon')
    expect(KnownModels.GEMINI_4_CARBON).toBe('gemini-4-carbon')
    expect(KnownModels.GEMINI_3_8_FLASH).toBe('gemini-3.8-flash')
    expect(KnownModels.FIREWORKS_GPT_OSS_20B).toBe('accounts/fireworks/models/gpt-oss-20b')
  })

  it('namespaces every Fireworks slug under accounts/fireworks/models/', () => {
    const fireworks = Object.entries(KnownModels)
      .filter(([key]) => key.startsWith('FIREWORKS_'))
      .map(([, value]) => value)
    expect(fireworks.length).toBeGreaterThan(0)
    for (const slug of fireworks) {
      expect(slug.startsWith('accounts/fireworks/models/')).toBe(true)
    }
  })

  it('narrows to KnownModel and is assignable to string', () => {
    const model: KnownModel = KnownModels.GPT_4O_MINI
    const asString: string = model
    expect(asString).toBe('gpt-4o-mini')
  })
})
