"""
Known model IDs the Aura gateway routes to.

This is *not* an exhaustive or authoritative list — the gateway decides which
models are actually available based on the providers it's configured with.
These constants exist for ergonomics: editor autocomplete, fewer typos in
model slugs, and discoverability of newer providers (e.g. Fireworks'
open-weight catalog). Any string is still accepted by ``responses.create``;
these are a convenience, not a constraint.

Example:
    from aura import AuraClient, KnownModels

    client = AuraClient(api_key="...")
    client.responses.create(
        model=KnownModels.FIREWORKS_GLM_5P2,
        input="Hello!",
    )
"""

from __future__ import annotations

from enum import Enum


class KnownModels(str, Enum):
    """A curated catalog of well-known model IDs.

    Subclasses ``str`` so members compare/serialize as their slug value and
    can be passed anywhere a model string is expected.
    """

    # Gateway aliases — the gateway picks the cheapest model expected to
    # answer well. See docs/api/auto-routing.md.
    AUTO = "auto"
    AUTO_COST = "auto:cost"
    AUTO_BALANCED = "auto:balanced"
    AUTO_QUALITY = "auto:quality"

    # OpenAI (newest line first)
    GPT_6_3_ASTRA = "gpt-6.3-astra"
    GPT_6_2_ASTRA = "gpt-6.2-astra"
    GPT_6_2_SOL = "gpt-6.2-sol"
    GPT_6_1_TERRA = "gpt-6.1-terra"
    GPT_6_1_SOL = "gpt-6.1-sol"
    GPT_6_SOL = "gpt-6-sol"
    GPT_6_LUNA = "gpt-6-luna"
    GPT_6_ASTRA = "gpt-6-astra"
    GPT_5_6_SOL = "gpt-5.6-sol"
    GPT_5_6_TERRA = "gpt-5.6-terra"
    GPT_5_6_LUNA = "gpt-5.6-luna"
    GPT_5_5 = "gpt-5.5"
    GPT_5_4 = "gpt-5.4"
    GPT_5_4_MINI = "gpt-5.4-mini"
    GPT_5_4_NANO = "gpt-5.4-nano"
    GPT_4O = "gpt-4o"
    GPT_4O_MINI = "gpt-4o-mini"

    # Anthropic (Claude 5-generation ids carry no date suffix)
    CLAUDE_FABLE_5_2 = "claude-fable-5-2"
    CLAUDE_FABLE_5_1 = "claude-fable-5-1"
    CLAUDE_OPUS_5_6 = "claude-opus-5-6"
    CLAUDE_SONNET_5_6 = "claude-sonnet-5-6"
    CLAUDE_OPUS_5_5 = "claude-opus-5-5"
    CLAUDE_SONNET_5_5 = "claude-sonnet-5-5"
    CLAUDE_HAIKU_5_5 = "claude-haiku-5-5"
    CLAUDE_OPUS_5 = "claude-opus-5"
    CLAUDE_SONNET_5 = "claude-sonnet-5"
    CLAUDE_OPUS_4_8 = "claude-opus-4-8"
    CLAUDE_OPUS_4_7 = "claude-opus-4-7"
    CLAUDE_SONNET_4_6 = "claude-sonnet-4-6"
    CLAUDE_HAIKU_4_5 = "claude-haiku-4-5-20251001"

    # Google
    GEMINI_HELIUM = "gemini-helium"
    GEMINI_4_NEON = "gemini-4-neon"
    GEMINI_4_CARBON = "gemini-4-carbon"
    GEMINI_4_HYDROGEN = "gemini-4-hydrogen"
    GEMINI_4_ARGON = "gemini-4-argon"
    GEMINI_3_8_FLASH = "gemini-3.8-flash"
    GEMINI_3_7_FLASH = "gemini-3.7-flash"
    GEMINI_3_6_FLASH = "gemini-3.6-flash"
    GEMINI_3_5_FLASH = "gemini-3.5-flash"
    GEMINI_3_5_FLASH_LITE = "gemini-3.5-flash-lite"
    GEMINI_3_PRO = "gemini-3-pro-preview"

    # Mistral AI (public preview)
    MISTRAL_5_FLASH = "mistral-5-flash"
    MISTRAL_5_NANO = "mistral-5-nano"

    # Together AI — serverless open-weight catalog
    TOGETHER_DEEPSEEK_V4_1_FLASH_1214 = "deepseek-ai/DeepSeek-V4.1-Flash-1214"
    TOGETHER_STEP_5 = "stepfun-ai/Step-5"
    TOGETHER_HY4 = "tencent/Hy4"

    # Fireworks AI — serverless open-weight catalog (see gateway issue #209).
    # IDs are namespaced as accounts/fireworks/models/<slug>.
    FIREWORKS_ULTRAMARINE_1P5_FLASH = "accounts/fireworks/models/ultramarine-1p5-flash"
    FIREWORKS_KIMI_K3P2_FLASH = "accounts/fireworks/models/kimi-k3p2-flash"
    FIREWORKS_GLM_5P4 = "accounts/fireworks/models/glm-5p4"
    FIREWORKS_MINIMAX_M4 = "accounts/fireworks/models/minimax-m4"
    FIREWORKS_DEEPSEEK_V4P1_FLASH_1214 = "accounts/fireworks/models/deepseek-v4p1-flash-1214"
    FIREWORKS_QWEN4_MAX = "accounts/fireworks/models/qwen4-max"
    FIREWORKS_HY4_FLASH = "accounts/fireworks/models/hy4-flash"
    FIREWORKS_DEEPSEEK_V4P1_FLASH = "accounts/fireworks/models/deepseek-v4p1-flash-1017"
    FIREWORKS_GLM_5P2 = "accounts/fireworks/models/glm-5p2"
    FIREWORKS_KIMI_K2P6 = "accounts/fireworks/models/kimi-k2p6"
    FIREWORKS_DEEPSEEK_V4_PRO = "accounts/fireworks/models/deepseek-v4-pro"
    FIREWORKS_QWEN3P6_PLUS = "accounts/fireworks/models/qwen3p6-plus"
    FIREWORKS_GPT_OSS_120B = "accounts/fireworks/models/gpt-oss-120b"
    FIREWORKS_GPT_OSS_20B = "accounts/fireworks/models/gpt-oss-20b"

    def __str__(self) -> str:  # pragma: no cover - trivial
        return self.value
