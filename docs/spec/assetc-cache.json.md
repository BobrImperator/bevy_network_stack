# `.assetc-cache.json`

The build cache: what the last build into an output directory compiled, so
the next one compiles only what changed. See
[`build.md`](../features/build.md#build-cache) for when it is read, written
and ignored.

It is a private file of the compiler, not an asset: games never read it, and
any file that does not match this spec (or that is missing) is treated as an
empty cache.

## Location

`<output>/.assetc-cache.json`, at the root of the output directory. One per
output, so each [target](assetc.toml.md#targets) with its own output has
its own.

## Encoding

JSON, UTF-8, written by assetc in one piece (pretty-printed, keys of
`assets` sorted).

```json
{
  "version": 1,
  "key": "9f2c4e1a7b3d5f60",
  "assets": {
    "textures/grass.atex.bin": {
      "stamp": "0c1d2e3f40516273",
      "warnings": []
    },
    "levels/one.adata.bin": {
      "stamp": "8a9b0c1d2e3f4051",
      "warnings": ["enemy goblin: hp 120 is above max 100"]
    }
  }
}
```

| Field | Type | Meaning |
|-------|------|---------|
| `version` | integer | Version of this format, `1`. Another version is an empty cache. |
| `key` | string | 16 lowercase hex digits: the cache key (a 64-bit hash). A key other than the current build's is an empty cache. |
| `assets` | object | One member per asset compiled successfully, by its output path relative to the output directory, `/`-separated (as in the [manifest](aman.bin.md)). |
| `assets.*.stamp` | string | 16 lowercase hex digits: the asset's stamp (a 64-bit hash). |
| `assets.*.warnings` | array of strings | The asset's warning messages from when it was built, without the `<source>: ` prefix. |

## Hashes

Both hashes are FNV-1a 64 (as for [asset IDs](../features/build.md#asset-ids))
of a text assetc builds from its own in-memory values. The text is not
stable across assetc builds, which is why the key includes the executable:

- **key**: the assetc version, the size and modification time of the
  running executable, the loaded config (target applied) and the texture
  format.
- **stamp**: the asset's job (the settings the plan gives it) and, for
  every file it reads, its path, size and modification time (nanoseconds
  since the Unix epoch).

A different value means "compile again"; nothing else is read from them.
