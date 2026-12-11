# User settings

assetc keeps settings that belong to the **user**, not to a project, in one
file in the user's home: credentials and options of outside services
(providers, integrations) such as OpenAI, for features like image generation
that call their APIs. They are shared by every project and never written to
`assetc.toml`, so a key is not committed with the project.

The file's format is in [`docs/spec/settings.toml.md`](../spec/settings.toml.md).

## Scope

This is groundwork: assetc reads the file and resolves each provider's
settings; no feature uses them yet, and there is no CLI or GUI to edit them.
The user writes the file by hand.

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
provider names (`OPENAI_API_KEY` for OpenAI). When set and not empty, the
variable **wins** over the file, as in most tools that take keys, so a key
can be swapped for one run without editing the file.

## Secrets

- assetc never prints, logs or shows a key: debug output of the settings
  shows `"***"` in its place.
- The file should be readable by its owner only (`chmod 600` on Unix).
