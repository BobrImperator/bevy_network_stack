# User settings

assetc keeps settings that belong to the **user**, not to a project, in one
file in the user's home: credentials and options of outside services
(providers, integrations) such as OpenAI, for features like image generation
that call their APIs. They are shared by every project and never written to
`assetc.toml`, so a key is not committed with the project.

The file's format is in [`docs/spec/settings.toml.md`](../spec/settings.toml.md).

## Scope

assetc reads the file and resolves each provider's settings. It is edited
in the [Global Settings dialog](#global-settings-dialog) or by hand. Used by
[GenAI](genai.md).

## Location

The first that applies:

1. `$ASSETC_SETTINGS`, when set and not empty: the path of the file itself
   (for tests, CI, or keeping several).
2. Windows: `%APPDATA%\assetc\settings.toml`.
3. Elsewhere (Linux, macOS, other Unix): `$XDG_CONFIG_HOME/assetc/settings.toml`
   when `XDG_CONFIG_HOME` is set to an absolute path, else
   `~/.config/assetc/settings.toml`.

When none can be found (no home directory), there are no user settings.

## Loading

- A missing file is not an error: every setting is unset.
- A file that cannot be read, is not valid TOML, or does not match the spec
  (wrong types, unknown keys) is an error naming the file and the problem.
  A feature that needs a provider reports it then; nothing else fails
  because of it.
- The file is read when a feature needs it, so edits apply without
  restarting assetc.

## Environment variables

A provider's secret can also come from the environment variable its
provider names (`OPENAI_API_KEY` for OpenAI, `GEMINI_API_KEY` for Gemini). When set and not empty, the
variable **wins** over the file, as in most tools that take keys, so a key
can be swapped for one run without editing the file.

## Global Settings dialog

**Edit → Global Settings…** edits the file. It works with or without a
project. A [dialog](gui.md#dialogs), 560 px wide:

```
Global Settings                        ~/.config/assetc/settings.toml
OpenAI
Any server with the OpenAI API: set its base URL.
API key        [ ••••••••••••••••       ] [eye]
Base URL       [ https://api.openai.com/v1 ]
Organization   [                        ]
Project        [                        ]
Image model    [ gpt-image-2.5-sunburst ]
OPENAI_API_KEY is set and is used instead of the key here.
Gemini (Nano Banana)
API key        [ ••••••••••••••••       ] [eye]
Base URL       [ https://generativelanguage.googleapis.com/v1beta ]
Image model    [ gemini-nano-banana-3   ]
error line                                  [Cancel] [Save]
```

The fields scroll when the window is too short for them.

- Title `Global Settings` (16 px), the file's path on the right in
  `TEXT_WEAK` (13 px).
- A section **OpenAI** (14 px) with the note `Any server with the OpenAI
  API: set its base URL.` (12 px, `TEXT_WEAK`), then one row per key of
  [`[providers.openai]`](../spec/settings.toml.md#providersopenai): a 120 px
  label and a single-line field.
- Empty fields show the default as hint text (`https://api.openai.com/v1`,
  `gpt-image-2.5-sunburst`) or an example (`sk-...`, `org-...`, `proj_...`).
- **API key** is masked (`•`); the `eye` / `eye-off` button next to it shows
  / hides it.
- A second section **Gemini (Nano Banana)** does the same for
  [`[providers.gemini]`](../spec/settings.toml.md#providersgemini): API key
  (masked, with its own eye button), Base URL and Image model.
- When `OPENAI_API_KEY` (`GEMINI_API_KEY`) is set and not empty, a line
  under its section (`TEXT_WEAK`) says `OPENAI_API_KEY is set and is used
  instead of the key here.` (with `GEMINI_API_KEY`).
- The bottom line shows, in red, the first problem of the edited values as
  [loading](#loading) checks them (a base URL not starting with `http://`
  or `https://`); **Save** is disabled while there is one.
- **Save** (or `Ctrl+S`) writes the file and closes the dialog; the status
  bar shows `Saved global settings`. A field left empty removes its key, so
  the default applies; a provider table left with no key is removed. Comments, other keys and formatting of the file are kept. The
  folder is created when missing, and on Unix the file is made readable by
  its owner only (mode `600`). A failure to write shows `Save failed:
  <reason>` in the bottom line and the dialog stays open.
- **Cancel** or `Escape` closes without writing; a click outside does
  nothing.
- If the file cannot be read or parsed when the dialog opens, it shows only
  that error and **Close**. Without a settings path (no home directory) it
  shows `No home directory for the settings file` and **Close**.

## Secrets

- assetc never prints, logs or shows a key: debug output of the settings
  shows `"***"` in its place.
- The file should be readable by its owner only (`chmod 600` on Unix);
  the dialog writes it that way.
