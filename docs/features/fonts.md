# Fonts

Font files in the Input tree can be inspected, previewed, and compiled into
a font with a signed-distance-field atlas: single-channel (SDF, the default)
or multi-channel (MSDF, for sharp corners at large sizes); see
[Build](#build).

## Kind

| Tab   | File                                   | Kind |
|-------|----------------------------------------|------|
| Input | `*.ttf`, `*.otf` (any case)            | Font |

Only the first font of a file is read. Web fonts (`*.woff`, `*.woff2`) and
collections (`*.ttc`) are not decoded and stay Ignored (the file tree still
shows them with the `type` icon, see [`gui.md`](gui.md#tree-icons)).

## Inspector

Info rows after Kind and Size:

| Row          | Value                                                           |
|--------------|-----------------------------------------------------------------|
| Family       | typographic family (name ID 16), else family (name ID 1)        |
| Style        | typographic subfamily (name ID 17), else subfamily (name ID 2)  |
| Version      | version string (name ID 5)                                      |
| Outlines     | `TrueType`, `CFF` or `CFF2`, by the outline table present       |
| Glyphs       | number of glyphs                                                |
| Characters   | number of Unicode characters the font maps                      |
| Units per em | font units per em                                               |
| Ascent       | ascender, in font units                                         |
| Descent      | descender, in font units (negative below the baseline)          |
| Line gap     | line gap, in font units                                         |

Names are the first Unicode entry with that ID; a missing name leaves its row
out. A file that is not a valid font shows an **Error** row
(`not a valid font: <reason>`) and the canvas shows "No preview".

After them, **Asset path** (`<path>.afont.bin`) and **Output** (`(not built)`
appended when it does not exist). No other Inspector tab applies to fonts.

## Specimen

Selecting a font shows a **specimen sheet** in the [canvas](canvas.md#2d):
an image rendered from the font, previewed like a 2D image (zoom, pan, fit,
zoom bar, checkerboard behind it).

- The view bar is empty (no `View` label, no buttons): a font has no 2D / 3D
  choice. The toolbar (Tile, Channels) is not shown.
- Rendered on the [inspector thread](inspector.md#loading) with
  [`ab_glyph`](https://docs.rs/ab_glyph): outlines are antialiased, without
  hinting. Glyphs are drawn in `TEXT` with their coverage as alpha, on a
  transparent background.
- Layout is per character: each glyph advances by its horizontal advance plus
  the `kern` table's kerning with the previous glyph. There is no shaping
  (no ligatures, no complex scripts); characters the font lacks show its
  `.notdef` glyph.
- Sizes are em sizes: a 24 px line has an em of 24 image pixels.

From top to bottom, with a 32 px margin on every side:

1. **Waterfall**: the pangram "The quick brown fox jumps over the lazy dog"
   at 12, 16, 24, 32, 48 and 72 px, one line each. Each line is as tall as
   the font's ascent − descent + line gap at that size; the first baseline
   sits one ascent below the top margin.
2. 32 px gap.
3. **Character grid**: the characters the font maps, by code point, skipping
   control and whitespace characters, at most the first 1024. 16 columns of
   64 × 64 px cells, outlined by 1 px lines in `TEXT_WEAK` at 30% opacity.
   Each glyph is drawn at 40 px, centered horizontally on its advance, with
   its ascent − descent centered vertically in the cell.

The sheet is as wide as its widest part (the 72 px line or the 1024 px grid)
plus the margins.

## Build

Every `*.ttf` / `*.otf` in `input` compiles, after assetc-cpp's `.hfont`,
into two assets. With `P` the input-relative path without the extension
(e.g. `ui/inter`):

| Output (in `output`) | Asset kind | Asset path | Holds |
|----------------------|------------|------------|-------|
| `P.afont.bin`            | font       | `P.afont.bin`  | glyph metrics, atlas rectangles, kerning ([spec](../spec/afont.bin.md)) |
| `P.atex.bin`             | texture    | `P`        | the SDF or MSDF atlas, see [spec](../spec/afont.bin.md#atlas) |

The build prints e.g. `ui/inter.ttf -> ui/inter.afont.bin (191 glyphs, 0
kerning pairs, 512 × 160 atlas)`, or `… 512 × 160 msdf atlas)` for an
[MSDF](#msdf) font.

- **Characters**: ASCII printable (U+0020–U+007E) and Latin-1 (U+00A0–U+00FF)
  that the font has, plus codepoint 0 for its `.notdef` glyph (drawn for
  anything it lacks).
- **Field**: a font matching a pattern of
  [`[fonts] msdf`](../spec/assetc.toml.md#fonts) gets an [MSDF](#msdf)
  atlas; every other font an SDF one.
- **Distance field**: each glyph is drawn at 48 px per em. Its bitmap covers
  its outline's bounding box at that size (rounded out to whole pixels) plus
  6 px on every side. Each texel holds `clamp(round(128 + d × 128 / 6), 0,
  255)`, where `d` is the distance in pixels from the texel's center to the
  outline, positive inside (non-zero winding). Curves are split into 16
  straight segments each for this. An SDF atlas holds `d` in R, G and B
  (alpha 255); an MSDF atlas holds it in A, see [MSDF](#msdf).
- **Atlas**: glyphs are packed in codepoint order into rows, left to right, a
  new row when the next one does not fit; the atlas is 512 texels wide (or
  the widest glyph), as tall as its rows, both rounded up to a multiple of 4.
  It is written as a linear RGBA8 texture, one mip level; `[textures]`
  settings do not apply.
- **Metrics** are the font's ascent, descent, line gap and advances divided
  by its units per em; **kerning** pairs come from its `kern` table, between
  the included characters.
- A font with no usable glyph fails (`no glyphs`), as does one that does not
  parse.

### MSDF

A single distance rounds every corner of a glyph once it is drawn much
larger than the 48 px it was made at. A **multi-channel** field (after
Chlumsky's [msdfgen](https://github.com/Chlumsky/msdfgen)) keeps corners
sharp: each of R, G and B holds the distance to only some of the outline's
edges, and a renderer takes their **median**, which is exact along edges
and cuts off at corners. A holds the true distance of an SDF atlas, for
effects that need a distance away from the outline (outlines, glows,
shadows), where the median is not one. Same glyph sizes, 6 px spread,
encoding and atlas packing as SDF.

1. **Edges**: each contour of the outline is a loop of edges (lines,
   quadratic and cubic curves) as the font gives them, scaled to 48 px per
   em; zero-length edges are dropped. For distances, each curve is split
   into 16 straight segments as for SDF, which belong to it.
2. **Corners**: the joint between two consecutive edges of a contour is a
   corner when their directions there (the outgoing tangent of the first,
   the incoming of the second, normalized) `a` and `b` have `a · b ≤ 0` or
   `|a × b| > sin(3)` (≈ 0.141, a turn of more than about 8°).
3. **Coloring**: every edge gets a color, a set of channels: **white**
   (R, G, B), **cyan** (G, B), **magenta** (R, B) or **yellow** (R, G).
   Per contour:
   - No corner: every edge white.
   - One corner (a teardrop): the contour is split, starting at the
     corner, into three runs of edges as even as possible (an edge split in
     three thirds when the contour has fewer than three edges), colored
     magenta, white, yellow.
   - Two or more corners: starting at the first corner (in the font's
     order) the color starts as cyan and moves on at every corner, magenta
     after cyan, yellow after magenta, cyan after yellow; when the last
     run would get the first run's color, it gets the remaining one, so
     the two runs meeting at the first corner differ.
4. **Inside side**: each edge's inside is the side of its midpoint that the
   glyph's non-zero winding rule calls inside, tested 1/64 px either way
   along its normal. An edge with both sides inside (where contours
   overlap) or both outside is not part of the outline and is left out
   below.
5. **Channels**: for each texel center `p` and each channel, among the
   edges whose color has that channel, the **nearest** one is taken (by
   true distance; ties go to the edge whose direction at its nearest point
   is least parallel to the line from it to `p`). The channel's distance is
   that edge's **signed pseudo-distance**: when the nearest point is an end
   of the edge, the distance to the edge's tangent line extended past that
   end, else the true distance; positive on the inside side. A channel with
   no edge (a contour that is all white has no cyan, …) takes the true
   distance. Each is encoded as for SDF.
6. **Clash correction** (msdfgen's legacy error correction): two texels next
   to each other (left–right or up–down) **clash** when, comparing their
   channel values normalized to 0–1, the second-largest of the three
   per-channel differences is at least `1.001 / distance_range`, the other
   texel was not already set to one value in R, G and B, and this texel's
   smallest-difference channel is no nearer to 0.5 than the other's. Every
   texel found clashing with a neighbor (all found first, then changed) has
   R, G and B set to its median.
7. **Sign correction**: a texel whose median and A disagree about inside
   (one ≥ 128, the other < 128) has R, G and B set to A, so overlaps and
   any coloring mistake fall back to the plain SDF there.

The atlas is still RGBA8, linear, one mip level: block compression would
mix the channels. The [`.afont.bin`](../spec/afont.bin.md#fontdesc-56-bytes)
sets flag bit 0 (`msdf`), and the [SDK](sdk.md)'s `Font` says so with
`is_msdf()`.

## Compiled fonts

Selecting an `.afont.bin` in the Output tree shows its Info rows: Format (`AFONT
v1, 3 chunks`), Field (`SDF`, or `MSDF` for flag bit 0), Glyphs, Kerning
pairs, Em size (`48 px`), Distance range (`11.95 texels`), Atlas (`512 × 160
px` and its output path, or `not found`), Ascent, Descent, Line gap (em,
three decimals), Asset path, Asset ID.

The [view bar](canvas.md#view-bar) offers **Atlas** (the default: the SDF or
MSDF atlas as a 2D image, with zoom and pan but no toolbar; an MSDF atlas
shows its colored RGB, alpha ignored) and **Chunks** (the
file's data as tables, like a compiled mesh's
[Chunks view](models.md#chunks-view)): `DESC` (Font descriptor, field by
field), `GLYPHS` (Glyphs: Codepoint as `U+0041 A`, Advance, Plane, UV) and
`KERNING` (Kerning pairs: Left, Right, Advance).

## Not yet

- Choosing the em size, spread or characters of an atlas; characters
  beyond Latin-1.
- A preview of compiled text drawn from the atlas (as a game would, SDF or
  MSDF).
- MSDF's newer error correction modes (msdfgen's edge-priority correction),
  and per-font settings in a sidecar.
