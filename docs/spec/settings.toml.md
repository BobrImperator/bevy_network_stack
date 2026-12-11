# `settings.toml`

The user's settings, shared by every project: credentials and options of
outside services (providers). See
[`docs/features/user-settings.md`](../features/user-settings.md) for where the
file is and how it is read.

## Encoding

- [TOML 1.1](https://toml.io/en/v1.1.0), UTF-8.
- Written by the user or by the [Global Settings dialog](../features/user-settings.md#global-settings-dialog), which keeps comments and keys it does not show.

## Schema

All keys are optional; a missing or empty file sets nothing. Unknown keys
and tables are errors, so a typo is reported instead of ignored.

| Key         | Type  | Default | Meaning |
|-------------|-------|---------|---------|
| `providers` | table | empty   | One table per outside service, see [`[providers]`](#providers). |

### `[providers]`

| Key      | Type  | Default | Meaning |
|----------|-------|---------|---------|
| `openai` | table | unset   | OpenAI, see [`[providers.openai]`](#providersopenai). |
| `gemini` | table | unset   | Google Gemini (Nano Banana), see [`[providers.gemini]`](#providersgemini). |

### `[providers.openai]`

| Key            | Type   | Default                       | Meaning |
|----------------|--------|-------------------------------|---------|
| `api_key`      | string | unset                         | Secret API key (`sk-…`). The environment variable `OPENAI_API_KEY`, when set and not empty, is used instead. |
| `base_url`     | string | `"https://api.openai.com/v1"` | API root, for a proxy or a compatible server. Must start with `http://` or `https://`; a trailing `/` is dropped. |
| `organization` | string | unset                         | Organization ID (`org-…`), sent as `OpenAI-Organization`. |
| `project`      | string | unset                         | Project ID (`proj_…`), sent as `OpenAI-Project`. |
| `image_model`  | string | `"gpt-image-2.5-sunburst"`    | Model picked first for [GenAI](../features/genai.md#model-picker): an OpenAI GPT image model (`gpt-image-2.5-sunburst`, `gpt-image-2.5-flare` for faster images, …) or the one a compatible server names. |

### `[providers.gemini]`

| Key            | Type   | Default                       | Meaning |
|----------------|--------|-------------------------------|---------|
| `api_key`      | string | unset                         | Gemini API key, sent as `x-goog-api-key`. The environment variable `GEMINI_API_KEY`, when set and not empty, is used instead. |
| `base_url`     | string | `"https://generativelanguage.googleapis.com/v1beta"` | API root. Must start with `http://` or `https://`; a trailing `/` is dropped. |
| `image_model`  | string | `"gemini-nano-banana-3"`      | Model picked first for [GenAI](../features/genai.md#model-picker) (`gemini-nano-banana-3`, `gemini-3.1-flash-image`, `gemini-3-pro-image`, …). |

Empty strings count as unset. A provider is **configured** when it has an
API key, from the file or the environment.

## Example

```toml
[providers.openai]
api_key = "sk-..."
# base_url = "https://api.openai.com/v1"
# organization = "org-..."
# project = "proj_..."
# image_model = "gpt-image-2.5-sunburst"

[providers.gemini]
api_key = "..."
# image_model = "gemini-nano-banana-3"
```
