# Textures

How a texture source is turned into a `.atex.bin` file: the texels in the
GPU's own format, every mip level, ready to upload
(see [`build.md`](build.md) for which sources are textures, and
[`docs/spec/atex.bin.md`](../spec/atex.bin.md) for the output format).

## Settings

Textures used by a [material](materials.md) take their color space from the
material slot instead of `linear`; `no_mipmaps` still applies to them.

Per-texture settings come from the `[textures]` table in
[`assetc.toml`](../spec/assetc.toml.md). Each setting is a list of glob
patterns matched against the source path relative to `input`, `/`-separated,
with its extension (e.g. `textures/rock_n.png`).

```toml
[textures]
linear = ["**/*_n.png", "**/*_orm.png"]
no_mipmaps = ["ui/**"]
```

| Setting      | Texture matching any pattern                 | Otherwise (default)        |
|--------------|----------------------------------------------|----------------------------|
| `linear`     | linear data (normal, roughness, masks, …)    | sRGB color                 |
| `no_mipmaps` | base level only                              | full mip chain             |
| `volume_luts` | color LUT (`*.cube`) as a 3D texture, see [`lut.md`](lut.md#build) | 2D strip |
| `r16`        | one channel of 16 bits, `R16_UNORM`, see [16-bit textures](#16-bit-textures) | as `format` says |

Two more keys are not glob lists: `format` (see [Format](#format)) and
`quality` (see [Quality](#quality)).

## Format

`[textures] format` picks the GPU format every texture of the build is
written in, one per [target](../spec/assetc.toml.md#targets): a desktop
target takes `bc`, a mobile one `astc`. A build makes the textures of one
target, so they hold only what that GPU reads natively; a game never
transcodes them.

```toml
[textures]
format = "bc"            # the default

[targets.mobile]
textures = { format = "astc" }
```

| `format` | Written as | 8-bit RGBA | R (texture paint) | RG (texture paint) | HDR cubemap |
|----------|------------|------------|-------------------|--------------------|-------------|
| `bc` (default) | BCn blocks, for desktop GPUs | `BC7` | `BC4` | `BC5` | `BC6H` (unsigned) |
| `astc`   | ASTC 4 × 4 blocks, for mobile GPUs | ASTC 4 × 4 LDR | ASTC 4 × 4, R in R, G, B; alpha 1 | ASTC 4 × 4, R in R, G, B; G in alpha | ASTC 4 × 4 HDR |
| `rgba`   | uncompressed | `R8G8B8A8` | `R8` | `R8G8` | `R16G16B16A16_SFLOAT` |
| `rgb`    | uncompressed, alpha dropped | `R8G8B8` | `R8` | `R8G8` | `R16G16B16_SFLOAT` |

- The [color space](#color-space) still applies: sRGB textures get the
  `_SRGB` variant of the format (`BC7_SRGB_BLOCK`, `ASTC_4x4_SRGB_BLOCK`,
  `R8G8B8_SRGB`), linear ones the `_UNORM` variant. R and RG textures are
  always linear. Mip levels are made from the 8-bit images as below, then
  each level is encoded on its own.
- Each texture records where its channels are (its
  [swizzle](../spec/atex.bin.md#swizzle)): an RG texture is read from R and
  G in BC5 and `R8G8`, from R and alpha in ASTC.
- Normal maps are encoded like any other linear RGBA texture (`BC7`, not
  `BC5`), so a shader reads X, Y, Z from R, G, B whatever the format.
- **Lookup textures stay `rgba`** whatever `format` says, since block
  compression would change the exact texels they are read for:
  [gradients](gradients.md), [palettes](palettes.md),
  [color LUTs](lut.md) and a model's
  [vertex color textures](vertex-colors.md#export).
- Encoding uses [imgio](https://crates.io/crates/imgio) (pure Rust ports of
  the Basis Universal and ARM astcenc encoders), straight to the target
  format, at the build's [quality](#quality):
  - `bc`: BC7 with basisu's `bc7f` (`bc7e` at `high` and `best`), BC4 and
    BC5 with basisu's BC4 encoder, BC6H with basisu's BC6H encoder.
  - `astc`: astcenc, 4 × 4 blocks, LDR (sRGB or linear) or HDR.
  - `rgba`, `rgb`: the texels as they are (HDR as IEEE half floats).
- An unknown value is an error when `assetc.toml` is read: `textures.format:
  unknown variant ...`. `uastc`, which older builds took, is one: Basis
  Universal textures need transcoding when a game loads them.
- Changing `format` rebuilds every texture.

### Block size

BC and ASTC store 4 × 4 blocks. Vulkan takes a block-compressed texture of
any size, but D3D and wgpu create one only when its width and height are
multiples of 4: a loader there has to make an 869 × 869 texture 872 × 872,
and the texture's UVs no longer reach its edges.

assetc never changes a texture's size for this (UVs made for the image
must keep matching it); it warns instead. A texture built from a source
file (an image, a noise) in `bc` or `astc`, whose width or height is not a
multiple of 4, gets the [build warning](build.md#cli)

```
warning: ui/panel.png: 869 × 869 px is not a multiple of 4: D3D and wgpu only create block-compressed textures in whole 4 × 4 blocks
```

and its Inspector Info shows a **Warning** row with the same message (from
`869 × 869 px`), its value in `ACCENT`. Lookup textures (kept `rgba`),
`rgba` and `rgb` builds, and sizes that are multiples of 4 get none.
[Atlases](atlases.md#settings) and font atlases are made in whole blocks,
so they never warn.

## Quality

`[textures] quality` trades build time for how close the blocks come to the
image; it only changes `bc` and `astc` textures.

```toml
[textures]
quality = "default"      # fastest, fast, default, high or best
```

| `quality` | BC7 | BC6H (basisu search) | ASTC (astcenc preset) |
|-----------|-----|-----------------------|-----------------------|
| `fastest` | `bc7f`, fastest | least | `fastest` |
| `fast`    | `bc7f`, fast | less | `fast` |
| `default` | `bc7f`, partly analytical | some | `medium` |
| `high`    | `bc7e`, slow (perceptual for sRGB) | more | `thorough` |
| `best`    | `bc7e`, slowest (perceptual for sRGB) | most | `exhaustive` |

BC4 and BC5 have one quality.

A 1024 × 1024 image takes about 0.01 s in BC7 and 0.1 s in ASTC at
`default`; `high` takes about 20 times longer in BC7 and twice as long in
ASTC, `best` longer still. Changing `quality`
rebuilds every texture; an unknown value is an error when `assetc.toml` is
read.

See [`docs/spec/atex.bin.md`](../spec/atex.bin.md#formats) for what each
format writes.

## Color space

- **sRGB** (default): the pixels are color. The texture is written in the
  `_SRGB` variant of its [format](#format) (`BC7_SRGB_BLOCK`,
  `R8G8B8A8_SRGB`, …), so the GPU decodes it to linear when sampling.
- **linear**: the pixels are data and are used as-is. The texture is
  written in the `_UNORM` variant (`BC7_UNORM_BLOCK`, `R8G8B8A8_UNORM`, …).

Alpha is always linear and straight (not premultiplied).

## Mipmaps

Unless the texture matches `no_mipmaps`, a full mip chain is written, down to
1×1. The levels are made by the [`assetc-mips`](mips-crate.md) crate, so
other programs can make the same ones. A texture with an [`.amipmap`](mipmaps.md) file next to it has the
chain that file describes instead: a chosen number of levels, any of them
from an image prepared by hand.

- Level count: `floor(log2(max(width, height))) + 1`.
- Level `n` size: `max(1, floor(width / 2^n))` × `max(1, floor(height / 2^n))`.
- Each level is computed from the previous level (8-bit values) with a box
  filter: texel `(x, y)` of a `w × h` level made from a `W × H` level is the
  average of the source texels with
  `floor(x·W/w) ≤ sx < floor((x+1)·W/w)` and
  `floor(y·H/h) ≤ sy < floor((y+1)·H/h)`. For even sizes that is the usual
  2×2 average; odd sizes fold the extra row/column into the last texel.
- **sRGB** textures are averaged in linear light: R, G, B are decoded with the
  sRGB transfer function, averaged, and encoded back. So a 2×2 checker of black
  and white becomes `188`, not `128`.
- **linear** textures and all alpha channels are averaged as stored.
- Results are rounded to the nearest 8-bit value (halves round up).
- Normal maps are averaged like any other linear data; the vectors are not
  renormalized.

### Alpha coverage

Generated levels can keep the **alpha coverage** of the texture: the share
of texels that pass an alpha cutoff stays the same on every level, so
cutouts (leaves, grass, fences) neither vanish nor fill in at a distance.
The levels are still generated; this only changes their alpha. It applies
to:

- the base color texture of a material with `alpha_mode = "mask"` (see
  [`materials.md`](materials.md#alpha-coverage)), at the material's
  `alpha_cutoff`, with its `alpha_coverage` method (`texels` by default);
- any image whose [`.amod`](../spec/amod.md#mipmaps) has a `[mipmaps]`
  `alpha_coverage` (`"texels"` or `"bilinear"`; `"off"` turns it off, also
  for a mask material's base color), at its `alpha_cutoff`, else the mask
  material's, else `0.5`. The image's own setting wins over the material's;
  for a base color with an opacity file it is the base color file's (or,
  without one, the opacity file's).

With `t = ceil(cutoff × 255)`:

1. Level 0's **coverage** `c` is the share of its texels with alpha ≥ `t`.
2. The levels are generated as above, each from the previous one before it
   is scaled.
3. Each generated level `n ≥ 1` gets a threshold `a` such that a share `c`
   of the level passes `a`, measured by the **method**:
   - **`texels`** (after Castaño's "alpha-tested mipmapping"): with `N`
     the level's texel count and `k = round(c × N)`, `a` is the `k`-th
     largest alpha of the level's texels.
   - **`bilinear`** (after Guerrilla Games' vegetation of *Horizon Zero
     Dawn*, GDC 2018): the level is measured as the GPU draws it
     magnified, bilinearly upsampled to level 0's size `W × H`. Sample
     `(x, y)` of the upsampled level, from a `w × h` level, sits at
     `u = (x + 0.5) · w / W − 0.5`, `v = (y + 0.5) · h / H − 0.5` in its
     texels; its alpha is the bilinear blend of the four texels around
     `(u, v)` (texel indices clamped to the edge), kept in 1/256 steps of an
     8-bit value (`round(alpha × 256)`, `0` to `65280`). With
     `k = round(c × W × H)`, `a` is the `k`-th largest of those samples,
     divided by 256. Since bilinear blending is linear, scaling the texels
     scales the samples alike: a level scaled to `a` → `t` draws about the
     share `c` at the cutoff even between its texels, where the `texels`
     method can be off for small levels.
4. Every alpha of the level becomes `min(255, round(alpha × t / a))`, so
   the texels (`texels`) or samples (`bilinear`) with alpha ≥ `a` pass.
   Fully opaque texels may clip at 255.
5. A level is left as it is when `k = 0` or `a = 0`. The whole texture is
   left as it is when the cutoff is 0 or level 0 has no alpha below 255.

Levels from [`.amipmap`](mipmaps.md) files are written as they are; only
generated levels are scaled. Noise is opaque and has no alpha coverage. The CLI line ends in `, alpha coverage`
(`(bc7, srgb, 11 levels, alpha coverage)`), or `, bilinear alpha coverage`
for the `bilinear` method, when the rule applies.

The `bilinear` method samples `W × H` per level, so it takes longer: about
a second for a 4096 × 4096 texture.

## 16-bit textures

Height maps, terrain heightfields and other data that 8 bits would band
are written as one 16-bit channel when they match a `[textures] r16`
pattern:

```toml
[textures]
r16 = ["terrain/**", "**/*.h.png"]
```

- The texture is written as `R16_UNORM` (one channel, two bytes a texel,
  no compression) whatever [`format`](#format) says: BC4 and ASTC keep
  about 8 bits, which is what the setting is there to avoid.
- It is linear, whatever `linear` or a material slot says.
- Its value is the source's red channel (a grayscale image's gray):
  - a **16-bit PNG** gives its own 16-bit values;
  - an **8-bit** image (PNG, JPEG, TGA) gives `v × 257` (`255` →
    `65535`), so it matches what an 8-bit texture would sample but has
    no more detail;
  - an **`.anoise`** is [generated](noise.md) in floating point and stored
    as `round(clamp(v, 0, 1) × 65535)`, never through 8 bits.
  [Modifiers](#modifiers) (an image's `.amod`, a noise's own) run on
  `value / 65535` and are stored the same way.
- **Mipmaps** are made from the previous level's 16-bit values with the
  [box filter](#mipmaps) of linear textures, rounded to the nearest 16-bit
  value (halves up). `no_mipmaps` still applies.
- It applies to textures built from an image or an `.anoise` file, on their
  own or in a [material](materials.md) slot (the `height` slot is the usual
  one: `brick.h.png`; its usage stays `height`). It does not apply to
  gradients, palettes, LUTs, atlases, fonts, HDR files or a model's
  textures, nor to sources only packed into another texture (an ORM
  input, an opacity file packed into a base color, a custom material's
  packs); patterns that match those are ignored.
- A texture with an [`.amipmap`](mipmaps.md) fails at its `.amipmap`:
  `<texture> is r16, which takes no custom mipmaps`.
- Alpha is dropped, so it has no [alpha coverage](#alpha-coverage).
- The CLI line reads `(r16, linear, 11 levels)`.
- Changing `r16` rebuilds the textures whose match changes.

A shader samples it as any one-channel texture (`.r`, `0` to `1`). See
[`atex.bin.md`](../spec/atex.bin.md#formats) for the format's values in
Vulkan, D3D and wgpu (where it needs the `TEXTURE_FORMAT_16BIT_NORM`
feature).

The Inspector shows such a source in 8 bits (the canvas, the Mipmaps tab);
its Info tab's **Format** row says `R16_UNORM, from 16 bits` (a 16-bit PNG,
or an `.anoise`) or `R16_UNORM, from 8 bits`.

## Modifiers

A `.png` / `.jpg` / `.jpeg` / `.tga` in `input` can carry the same modifier stack as
an [`.anoise`](noise.md#modifiers-tab) file, kept in its
[`.amod`](../spec/amod.md#modifiers) sidecar (`brick.jpg.amod`) and edited
in the Inspector's Modifiers tab.

- The enabled modifiers run, in order, every time assetc loads the image:
  the build (as a plain texture, in a material slot, packed into an ORM
  texture, as an environment-map face), the canvas and the Inspector. What
  the canvas shows is what is exported.
- They work on the stored 8-bit values divided by 255; sRGB images are not
  linearized first. Alpha is kept as it is.
- A grayscale image becomes RGB when an enabled `colorize` is present (the
  Inspector's channels follow).
- The source file itself is never changed.
- A sidecar that does not parse fails the image like an undecodable file
  (`brick.jpg.amod: <problem>`).
- **Modifiers tab**: for images in the Input tree it works exactly as for
  `.anoise` files (see [`noise.md`](noise.md#modifiers-tab)), but saves to the
  sidecar: adding the first modifier creates `<file>.amod`, and removing the
  last deletes it (unless it holds other settings).

## Output

CLI lines show the settings used, for example:

```
textures/Grass.png -> textures/Grass.atex.bin (bc7, srgb, 10 levels)
textures/rock_n.png -> textures/rock_n.atex.bin (bc7, linear, 10 levels)
ui/button.png -> ui/button.atex.bin (bc7, srgb, 1 level)
textures/rock.png -> textures/rock.atex.bin (bc7, srgb, 9 levels, 2 custom)
```

The first word is the format written: `bc7`, `bc4`, `bc5`, `bc6h`,
`astc 4x4`, `astc 4x4 hdr`, `rgba8`, `rgb8`, `r8`,
`rg8`, `r16`, `rgba16f` or `rgb16f`. The last one has an
[`.amipmap`](mipmaps.md#build): two of its levels come from files.
