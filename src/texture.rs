//! Texture settings and mip generation, see docs/features/textures.md.

use globset::{GlobBuilder, GlobSet, GlobSetBuilder};

use crate::config;

// Colors and images are assetc-colors'; see docs/features/colors.md.
pub use assetc_colors::Image;
use assetc_colors::space::srgb_byte_to_linear;
pub use assetc_colors::space::{ColorSpace, linear_to_srgb, srgb_to_linear};

/// `[textures]` with its patterns compiled.
pub struct Settings {
    linear: GlobSet,
    no_mipmaps: GlobSet,
    volume_luts: GlobSet,
    r16: GlobSet,
}

impl Settings {
    pub fn new(textures: &config::Textures) -> Result<Self, globset::Error> {
        Ok(Self {
            linear: glob_set(&textures.linear)?,
            no_mipmaps: glob_set(&textures.no_mipmaps)?,
            volume_luts: glob_set(&textures.volume_luts)?,
            r16: glob_set(&textures.r16)?,
        })
    }

    /// `source` is the input-relative, `/`-separated path with extension.
    pub fn color_space(&self, source: &str) -> ColorSpace {
        if self.linear.is_match(source) {
            ColorSpace::Linear
        } else {
            ColorSpace::Srgb
        }
    }

    pub fn mipmaps(&self, source: &str) -> bool {
        !self.no_mipmaps.is_match(source)
    }

    /// Whether a color LUT compiles as a 3D texture rather than a strip.
    pub fn volume_lut(&self, source: &str) -> bool {
        self.volume_luts.is_match(source)
    }

    /// Whether a texture is written as one 16-bit channel; see
    /// docs/features/textures.md#16-bit-textures.
    pub fn r16(&self, source: &str) -> bool {
        self.r16.is_match(source)
    }
}

pub fn glob_set(patterns: &[String]) -> Result<GlobSet, globset::Error> {
    let mut set = GlobSetBuilder::new();
    for pattern in patterns {
        set.add(GlobBuilder::new(pattern).literal_separator(true).build()?);
    }
    set.build()
}

/// Levels in a full chain down to 1×1: `floor(log2(max(width, height))) + 1`.
pub fn level_count(width: u32, height: u32) -> usize {
    (u32::BITS - width.max(height).max(1).leading_zeros()) as usize
}

/// `base` followed by every smaller level down to 1×1.
pub fn mip_chain(base: Image, color: ColorSpace) -> Vec<Image> {
    let mut levels = vec![base];
    loop {
        let prev = levels.last().unwrap();
        if prev.width == 1 && prev.height == 1 {
            return levels;
        }
        let next = downsample(prev, color);
        levels.push(next);
    }
}

/// One channel of 16-bit values, row by row; see docs/features/textures.md#16-bit-textures.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Gray16 {
    pub width: u32,
    pub height: u32,
    pub values: Vec<u16>,
}

impl Gray16 {
    /// An 8-bit image's red, widened (`v × 257`).
    pub fn widened(image: &Image) -> Self {
        Self {
            width: image.width,
            height: image.height,
            values: image
                .texels()
                .iter()
                .map(|t| u16::from(t[0]) * 257)
                .collect(),
        }
    }

    /// As 8-bit gray, for showing.
    pub fn narrowed(&self) -> Image {
        let pixels = self
            .values
            .iter()
            .flat_map(|v| {
                let v = ((u32::from(*v) + 128) / 257) as u8;
                [v, v, v, 255]
            })
            .collect();
        Image {
            width: self.width,
            height: self.height,
            pixels,
        }
    }
}

/// `base` followed by every smaller level down to 1×1, each box filtered from the one above
/// as a linear texture's, in 16 bits.
pub fn mip_chain16(base: Gray16) -> Vec<Gray16> {
    let mut levels = vec![base];
    loop {
        let prev = levels.last().unwrap();
        if prev.width == 1 && prev.height == 1 {
            return levels;
        }
        let next = downsample16(prev);
        levels.push(next);
    }
}

/// The next smaller level of `src`, as [`downsample`] makes it, rounded half up.
pub fn downsample16(src: &Gray16) -> Gray16 {
    let (sw, sh) = (src.width as usize, src.height as usize);
    let (dw, dh) = ((sw / 2).max(1), (sh / 2).max(1));
    let mut values = Vec::with_capacity(dw * dh);
    for y in 0..dh {
        let (y0, y1) = (y * sh / dh, (y + 1) * sh / dh);
        for x in 0..dw {
            let (x0, x1) = (x * sw / dw, (x + 1) * sw / dw);
            let mut sum = 0u64;
            for sy in y0..y1 {
                sum += src.values[sy * sw + x0..sy * sw + x1]
                    .iter()
                    .map(|v| u64::from(*v))
                    .sum::<u64>();
            }
            let n = ((x1 - x0) * (y1 - y0)) as u64;
            values.push(((2 * sum + n) / (2 * n)) as u16);
        }
    }
    Gray16 {
        width: dw as u32,
        height: dh as u32,
        values,
    }
}

/// How [`keep_coverage`] measures the share of a level that passes the cutoff; see
/// docs/features/textures.md#alpha-coverage.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CoverageMethod {
    /// On the level's texels.
    Texels,
    /// On the level bilinearly upsampled to level 0's size.
    Bilinear,
}

/// Mipmaps that keep the share of texels passing `cutoff`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Coverage {
    pub cutoff: f32,
    pub method: CoverageMethod,
}

/// Scales the alpha of every level after the first (but those `fixed`, from files) so the share
/// of texels passing the cutoff stays level 0's; false when the texture is left as it is. See
/// docs/features/textures.md#alpha-coverage.
pub fn keep_coverage(levels: &mut [Image], fixed: &[bool], coverage: Coverage) -> bool {
    let Some((first, rest)) = levels.split_first_mut() else {
        return false;
    };
    if coverage.cutoff <= 0.0 || first.texels().iter().all(|t| t[3] == 255) {
        return false;
    }
    let t = (coverage.cutoff * 255.0).ceil().min(255.0) as u32;
    let total = first.texels().len();
    let passing = first
        .texels()
        .iter()
        .filter(|p| u32::from(p[3]) >= t)
        .count();
    let share = passing as f64 / total as f64;
    let size = (first.width, first.height);
    for (n, level) in rest.iter_mut().enumerate() {
        if fixed.get(n + 1).copied().unwrap_or(false) {
            continue;
        }
        // The threshold, in 1/256 steps of an 8-bit alpha.
        let a = match coverage.method {
            CoverageMethod::Texels => {
                let mut alphas: Vec<u8> = level.texels().iter().map(|p| p[3]).collect();
                let k = (share * alphas.len() as f64).round() as usize;
                if k == 0 {
                    continue;
                }
                alphas.sort_unstable_by(|a, b| b.cmp(a));
                u64::from(alphas[k - 1]) * 256
            }
            CoverageMethod::Bilinear => {
                let histogram = upsampled_alpha_histogram(level, size);
                let k = (share * f64::from(size.0) * f64::from(size.1)).round() as u64;
                match kth_largest(&histogram, k) {
                    Some(a) => a as u64,
                    None => continue,
                }
            }
        };
        if a == 0 {
            continue;
        }
        let t = u64::from(t) * 256;
        for texel in level.texels_mut() {
            let alpha = u64::from(texel[3]);
            let scaled = match coverage.method {
                // Rounded half up, in integers: round(alpha × t / a).
                CoverageMethod::Texels => (2 * alpha * t + a) / (2 * a),
                // Rounded up, so every sample ≥ a still blends to ≥ t: ceil(alpha × t / a).
                CoverageMethod::Bilinear => (alpha * t).div_ceil(a),
            };
            texel[3] = scaled.min(255) as u8;
        }
    }
    true
}

/// The alpha of `level` bilinearly upsampled to `width × height`, counted in 1/256 steps of an
/// 8-bit value: `histogram[v]` samples have `round(alpha × 256) = v`. Texel indices are clamped
/// to the edge. See docs/features/textures.md#alpha-coverage.
fn upsampled_alpha_histogram(level: &Image, (width, height): (u32, u32)) -> Vec<u64> {
    let (w, h) = (level.width as usize, level.height as usize);
    let alpha: Vec<f32> = level.texels().iter().map(|p| f32::from(p[3])).collect();
    // The two source texels and the weight of the second, along one axis.
    let taps = |out: u32, src: usize| -> Vec<(usize, usize, f32)> {
        (0..out)
            .map(|x| {
                let u = (f64::from(x) + 0.5) * src as f64 / f64::from(out) - 0.5;
                let i = u.floor();
                let f = (u - i) as f32;
                let clamp = |i: f64| i.clamp(0.0, (src - 1) as f64) as usize;
                (clamp(i), clamp(i + 1.0), f)
            })
            .collect()
    };
    let (xs, ys) = (taps(width, w), taps(height, h));
    let mut histogram = vec![0u64; 255 * 256 + 1];
    // Each source row pair blended along x once per output row.
    let mut row = vec![0f32; width as usize];
    for &(y0, y1, fy) in &ys {
        let (r0, r1) = (&alpha[y0 * w..][..w], &alpha[y1 * w..][..w]);
        for (out, &(x0, x1, fx)) in row.iter_mut().zip(&xs) {
            let top = r0[x0] + (r0[x1] - r0[x0]) * fx;
            let bottom = r1[x0] + (r1[x1] - r1[x0]) * fx;
            *out = top + (bottom - top) * fy;
        }
        for v in &row {
            histogram[((v * 256.0).round() as usize).min(255 * 256)] += 1;
        }
    }
    histogram
}

/// The `k`-th largest value counted by `histogram` (1-based); `None` when `k` is 0.
fn kth_largest(histogram: &[u64], k: u64) -> Option<usize> {
    if k == 0 {
        return None;
    }
    let mut seen = 0;
    for (value, count) in histogram.iter().enumerate().rev() {
        seen += count;
        if seen >= k {
            return Some(value);
        }
    }
    Some(0)
}

/// The next smaller level of `src`, box filtered; see docs/features/textures.md#mipmaps.
pub fn downsample(src: &Image, color: ColorSpace) -> Image {
    let (sw, sh) = (src.width as usize, src.height as usize);
    let (dw, dh) = ((sw / 2).max(1), (sh / 2).max(1));
    let mut pixels = Vec::with_capacity(dw * dh * 4);
    for y in 0..dh {
        let (y0, y1) = (y * sh / dh, (y + 1) * sh / dh);
        for x in 0..dw {
            let (x0, x1) = (x * sw / dw, (x + 1) * sw / dw);
            let mut sum = [0.0f32; 4];
            for sy in y0..y1 {
                for sx in x0..x1 {
                    let p = &src.pixels[(sy * sw + sx) * 4..][..4];
                    for c in 0..4 {
                        sum[c] += match (color, c) {
                            (ColorSpace::Srgb, 0..3) => srgb_byte_to_linear(p[c]),
                            _ => p[c] as f32 / 255.0,
                        };
                    }
                }
            }
            let n = ((x1 - x0) * (y1 - y0)) as f32;
            for (c, sum) in sum.into_iter().enumerate() {
                let v = sum / n;
                let v = match (color, c) {
                    (ColorSpace::Srgb, 0..3) => linear_to_srgb(v),
                    _ => v,
                };
                pixels.push((v * 255.0).round().clamp(0.0, 255.0) as u8);
            }
        }
    }
    Image {
        width: dw as u32,
        height: dh as u32,
        pixels,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mipmaps_keep_alpha_coverage() {
        // A quarter of level 0 passes 0.5: one texel of each 2 × 2 block.
        let base = Image::from_fn(4, 4, |x, y| {
            let a = if x % 2 == 0 && y % 2 == 0 { 255 } else { 40 };
            [0, 0, 0, a]
        });
        let mut levels = mip_chain(base, ColorSpace::Linear);
        // Box filtered, (255 + 3 × 40) / 4 = 94: nothing would pass.
        assert!(levels[1].texels().iter().all(|t| t[3] == 94));
        assert!(keep_coverage(&mut levels, &[], texels(0.5)));
        // round(4 × 0.25) = 1 texel kept: the largest, 94, becomes t = 128 (ties pass too).
        assert!(levels[1].texels().iter().all(|t| t[3] == 128));
        assert_eq!(levels[0].texels()[0][3], 255);

        // A level from a file is kept; nothing to keep without alpha or cutoff.
        let mut fixed = mip_chain(
            Image::from_fn(4, 4, |_, _| [0, 0, 0, 94]),
            ColorSpace::Linear,
        );
        assert!(keep_coverage(&mut fixed, &[false, true], texels(0.5)));
        assert_eq!(fixed[1].texels()[0][3], 94);
        let mut opaque = mip_chain(Image::filled(4, 4, [0, 0, 0, 255]), ColorSpace::Linear);
        assert!(!keep_coverage(&mut opaque, &[], texels(0.5)));
        let mut any = mip_chain(Image::filled(4, 4, [0, 0, 0, 94]), ColorSpace::Linear);
        assert!(!keep_coverage(&mut any, &[], texels(0.0)));
    }

    fn texels(cutoff: f32) -> Coverage {
        Coverage {
            cutoff,
            method: CoverageMethod::Texels,
        }
    }

    fn bilinear(cutoff: f32) -> Coverage {
        Coverage {
            cutoff,
            method: CoverageMethod::Bilinear,
        }
    }

    #[test]
    fn mipmaps_in_16_bits() {
        // 1000 and 1003 average to 1001.5: rounded up, where 8 bits would have no step at all.
        let base = Gray16 {
            width: 3,
            height: 2,
            values: vec![1000, 1003, 7, 1000, 1003, 7],
        };
        let levels = mip_chain16(base);
        // Odd width folds the last column in: (2 × 1000 + 2 × 1003 + 2 × 7) / 6 = 670.
        assert_eq!(levels[1].values, [670]);
        assert_eq!(levels.len(), level_count(3, 2));
        let even = Gray16 {
            width: 2,
            height: 1,
            values: vec![1000, 1003],
        };
        assert_eq!(downsample16(&even).values, [1002]);
        let image = Image::from_fn(2, 1, |x, _| [x as u8 * 255, 0, 0, 255]);
        let wide = Gray16::widened(&image);
        assert_eq!(wide.values, [0, 65535]);
        assert_eq!(wide.narrowed().pixels, [0, 0, 0, 255, 255, 255, 255, 255]);
    }

    #[test]
    fn upsampling_blends_between_texels() {
        // 2 × 1 of alpha 0 and 255 drawn at 4 × 1: samples at u = -0.25, 0.25, 0.75, 1.25.
        let level = Image::from_fn(2, 1, |x, _| [0, 0, 0, if x == 0 { 0 } else { 255 }]);
        let histogram = upsampled_alpha_histogram(&level, (4, 1));
        let samples: Vec<usize> = (0..histogram.len())
            .flat_map(|v| std::iter::repeat_n(v, histogram[v] as usize))
            .collect();
        // 0, 0.25 × 255 × 256, 0.75 × 255 × 256, 255 × 256.
        assert_eq!(samples, [0, 16320, 48960, 65280]);
        assert_eq!(kth_largest(&histogram, 2), Some(48960));
        assert_eq!(kth_largest(&histogram, 0), None);
        // A level at level 0's size is its own texels.
        let same = upsampled_alpha_histogram(&level, (2, 1));
        assert_eq!((same[0], same[65280]), (1, 1));
    }

    #[test]
    fn bilinear_coverage_holds_between_texels() {
        // Leaves: discs of different sizes with a soft rim, scattered by a hash.
        let discs: Vec<(f32, f32, f32)> = (0u32..40)
            .map(|i| {
                let h = i.wrapping_mul(2_654_435_761).rotate_left(7) ^ (i * 40_503);
                let at = |shift: u32| ((h >> shift) & 255) as f32 / 2.0;
                (at(0), at(8), 2.0 + (h >> 16 & 7) as f32)
            })
            .collect();
        let base = Image::from_fn(128, 128, |x, y| {
            let (x, y) = (x as f32 + 0.5, y as f32 + 0.5);
            let a = discs
                .iter()
                .map(|(cx, cy, r)| r + 0.5 - ((x - cx).powi(2) + (y - cy).powi(2)).sqrt())
                .fold(0.0f32, f32::max)
                .clamp(0.0, 1.0);
            [0, 0, 0, (a * 255.0).round() as u8]
        });
        // The share drawn at the cutoff when level `n` is magnified to level 0's size.
        let drawn = |levels: &[Image], n: usize| {
            let histogram = upsampled_alpha_histogram(&levels[n], (128, 128));
            let passing: u64 = histogram[128 * 256..].iter().sum();
            passing as f64 / (128.0 * 128.0)
        };
        let plain = mip_chain(base, ColorSpace::Linear);
        let share = drawn(&plain, 0);
        assert!(share > 0.1 && share < 0.5, "{share}");
        // Box filtered, the leaves thin out.
        assert!(drawn(&plain, 4) < share / 2.0);
        let mut kept = plain.clone();
        assert!(keep_coverage(&mut kept, &[], bilinear(0.5)));
        assert_eq!(kept[0], plain[0]);
        for n in 1..kept.len() - 2 {
            let level = drawn(&kept, n);
            assert!(
                (level / share - 1.0).abs() < 0.05,
                "level {n}: {level} of {share}"
            );
        }
    }

    fn settings(linear: &[&str], no_mipmaps: &[&str]) -> Settings {
        Settings::new(&config::Textures {
            linear: linear.iter().map(|s| s.to_string()).collect(),
            no_mipmaps: no_mipmaps.iter().map(|s| s.to_string()).collect(),
            ..Default::default()
        })
        .unwrap()
    }

    fn checker(w: u32, h: u32) -> Image {
        let pixels = (0..w * h)
            .flat_map(|i| {
                let v = if (i % w + i / w).is_multiple_of(2) {
                    0
                } else {
                    255
                };
                [v, v, v, v]
            })
            .collect();
        Image {
            width: w,
            height: h,
            pixels,
        }
    }

    #[test]
    fn defaults_are_srgb_with_mipmaps() {
        let s = settings(&[], &[]);
        assert_eq!(s.color_space("a/b.png"), ColorSpace::Srgb);
        assert!(s.mipmaps("a/b.png"));
    }

    #[test]
    fn globs_match_relative_paths() {
        let s = settings(&["**/*_n.png"], &["ui/**"]);
        assert_eq!(s.color_space("rock_n.png"), ColorSpace::Linear);
        assert_eq!(s.color_space("a/b/rock_n.png"), ColorSpace::Linear);
        assert_eq!(s.color_space("rock_n.PNG"), ColorSpace::Srgb);
        assert_eq!(s.color_space("rock.png"), ColorSpace::Srgb);
        assert!(!s.mipmaps("ui/button.png"));
        assert!(!s.mipmaps("ui/a/b.png"));
        assert!(s.mipmaps("textures/ui.png"));
    }

    #[test]
    fn star_does_not_cross_directories() {
        let s = settings(&["*.png"], &[]);
        assert_eq!(s.color_space("a.png"), ColorSpace::Linear);
        assert_eq!(s.color_space("dir/a.png"), ColorSpace::Srgb);
    }

    #[test]
    fn invalid_pattern_is_an_error() {
        let textures = config::Textures {
            linear: vec!["[".into()],
            no_mipmaps: vec![],
            ..Default::default()
        };
        assert!(Settings::new(&textures).is_err());
    }

    #[test]
    fn chain_sizes_go_down_to_one() {
        let sizes: Vec<_> = mip_chain(checker(5, 2), ColorSpace::Linear)
            .iter()
            .map(|l| (l.width, l.height))
            .collect();
        assert_eq!(sizes, [(5, 2), (2, 1), (1, 1)]);
        assert_eq!(mip_chain(checker(1, 1), ColorSpace::Srgb).len(), 1);
        assert_eq!(mip_chain(checker(256, 64), ColorSpace::Srgb).len(), 9);
        for (w, h) in [(1, 1), (5, 2), (256, 64), (3, 7), (1000, 1)] {
            assert_eq!(
                level_count(w, h),
                mip_chain(checker(w, h), ColorSpace::Linear).len()
            );
        }
    }

    #[test]
    fn srgb_averages_in_linear_light() {
        let levels = mip_chain(checker(2, 2), ColorSpace::Srgb);
        // Color 188 (0.5 linear), alpha averaged as stored.
        assert_eq!(levels[1].pixels, [188, 188, 188, 128]);
    }

    #[test]
    fn linear_averages_as_stored() {
        let levels = mip_chain(checker(2, 2), ColorSpace::Linear);
        assert_eq!(levels[1].pixels, [128, 128, 128, 128]);
    }

    #[test]
    fn odd_sizes_fold_last_row_and_column() {
        let base = Image {
            width: 3,
            height: 1,
            pixels: [0u8, 30, 90].iter().flat_map(|&v| [v, v, v, 255]).collect(),
        };
        let levels = mip_chain(base, ColorSpace::Linear);
        assert_eq!(levels[1].pixels, [40, 40, 40, 255]);
    }

    #[test]
    fn srgb_round_trips_uniform_color() {
        let base = Image {
            width: 4,
            height: 4,
            pixels: [10u8, 100, 200, 50].repeat(16),
        };
        for level in mip_chain(base, ColorSpace::Srgb) {
            assert_eq!(&level.pixels[..4], [10, 100, 200, 50]);
        }
    }
}
