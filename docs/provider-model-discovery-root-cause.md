# Provider model discovery root cause

## Finding

The OpenRouter picker is sourced from llmtrack's bundled LiteLLM pricing file,
not from OpenRouter's model discovery API. `Catalog::models_for` only returns
entries whose `litellm_provider` is `openrouter`, and the picker calls
`/api/catalog` with a 1,000-row limit. That price snapshot contains 21
OpenRouter models. The current public OpenRouter `GET /api/v1/models` response
contains 464 text models, including `qwen/qwen4-35b-a3b`; 440 of those IDs do
not have a matching key in the bundled price snapshot.

This is a catalogue source and pricing-catalogue restriction. It is not a
pagination or frontend search bug: filtering the raw OpenRouter response down
to the pricing snapshot leaves only 21 entries before the frontend sees them.
The frontend searches all entries it receives and has no render-count cap. The
backend's API does impose a maximum `limit=1000`, but that is above the current
catalogue size and is not the cause.

## Compatibility and account availability

OpenRouter documents `GET /api/v1/models` as the list of model metadata and
defaults its output-modality filter to text. The public catalogue does not
require an account key and is the appropriate source for discovery while a
provider is being configured. OpenRouter also exposes `models.listForUser`,
which filters against provider preferences, privacy settings, and guardrails.
That view requires a configured OpenRouter credential; the add-model flow has
no credential before the user selects a model, and the repository has no
account-wide OpenRouter credential setting. We could not compare to a
particular account's filtered view without a credential. Manual model IDs
remain available for account-specific or private models. See the [OpenRouter
model API docs](https://openrouter.ai/docs/api/api-reference/models/get-models)
and [TypeScript SDK model methods](https://openrouter.ai/docs/client-sdks/typescript/api-reference/models/models).

The live catalogue should be joined to the pricing file only when a matching
pricing entry exists. A missing price must not hide an otherwise compatible
model, and selecting a model must not alter pricing, credentials, routing,
fallbacks, virtual keys, or existing model rows.

## Deployment

Build and roll out the new llmtrack image using the deployment's normal
release process. This change adds no database migration and stores the cached
provider response in the existing `settings` table. Keep the current SQLite
database and persistent volume mounted across the update, and retain the
existing encryption secret and provider credentials. Do not recreate the
volume or reset the database. No production deployment was performed while
developing this change.

## Reproduction

On 2026-12-06, a direct comparison of the public OpenRouter response and
`pricing/model_prices.json` reported:

```text
OpenRouter text models: 464
OpenRouter priced entries in bundled snapshot: 21
API models with no price-list match: 440
qwen/qwen4-35b-a3b in bundled snapshot: no
```

The source endpoint is documented at
<https://openrouter.ai/docs/api/api-reference/models/get-models>.
