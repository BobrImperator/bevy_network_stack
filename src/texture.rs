//! Texture settings, see docs/features/textures.md; mip generation is the assetc-mips crate
//! (docs/features/mips-crate.md).

use globset::{GlobBuilder, GlobSet, GlobSetBuilder};

use crate::config;

// Colors and images are assetc-colors'; see docs/features/colors.md.
pub use assetc_colors::Image;
pub use assetc_colors::space::{ColorSpace, linear_to_srgb, srgb_to_linear};
// Mip chains; see docs/features/mips-crate.md.
pub use assetc_mips::{
    Coverage, CoverageMethod, Gray16, downsample, keep_coverage, level_count, mip_chain,
    mip_chain16,
};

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

#[cfg(test)]
mod tests {
    use super::*;

    fn settings(linear: &[&str], no_mipmaps: &[&str]) -> Settings {
        Settings::new(&config::Textures {
            linear: linear.iter().map(|s| s.to_string()).collect(),
            no_mipmaps: no_mipmaps.iter().map(|s| s.to_string()).collect(),
            ..Default::default()
        })
        .unwrap()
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
}
