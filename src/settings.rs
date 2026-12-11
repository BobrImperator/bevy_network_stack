//! The user's settings: credentials and options of outside services, shared
//! by every project. See docs/features/user-settings.md and
//! docs/spec/settings.toml.md.

use std::fmt;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde::Deserialize;

/// Environment variable naming the settings file itself.
pub const PATH_VAR: &str = "ASSETC_SETTINGS";
const DIR_NAME: &str = "assetc";
const FILE_NAME: &str = "settings.toml";

pub const OPENAI_KEY_VAR: &str = "OPENAI_API_KEY";
pub const OPENAI_BASE_URL: &str = "https://api.openai.com/v1";
pub const OPENAI_IMAGE_MODEL: &str = "gpt-image-1";

#[derive(Debug, Default, Clone, PartialEq, Eq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Settings {
    pub providers: Providers,
}

#[derive(Debug, Default, Clone, PartialEq, Eq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Providers {
    pub openai: Option<OpenAiSettings>,
}

/// `[providers.openai]` as written.
#[derive(Default, Clone, PartialEq, Eq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct OpenAiSettings {
    pub api_key: Option<String>,
    pub base_url: Option<String>,
    pub organization: Option<String>,
    pub project: Option<String>,
    pub image_model: Option<String>,
}

impl fmt::Debug for OpenAiSettings {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("OpenAiSettings")
            .field("api_key", &self.api_key.as_ref().map(|_| "***"))
            .field("base_url", &self.base_url)
            .field("organization", &self.organization)
            .field("project", &self.project)
            .field("image_model", &self.image_model)
            .finish()
    }
}

/// A configured OpenAI provider: its key from the environment or the file.
#[derive(Clone, PartialEq, Eq)]
pub struct OpenAi {
    pub api_key: String,
    /// Without a trailing `/`.
    pub base_url: String,
    pub organization: Option<String>,
    pub project: Option<String>,
    pub image_model: String,
}

impl fmt::Debug for OpenAi {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("OpenAi")
            .field("api_key", &"***")
            .field("base_url", &self.base_url)
            .field("organization", &self.organization)
            .field("project", &self.project)
            .field("image_model", &self.image_model)
            .finish()
    }
}

#[derive(Debug)]
pub enum Error {
    Io(PathBuf, io::Error),
    Parse(PathBuf, String),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Io(path, e) => write!(f, "{}: {e}", path.display()),
            Error::Parse(path, e) => write!(f, "{}: {e}", path.display()),
        }
    }
}

impl std::error::Error for Error {}

/// The process environment, as the lookup the functions below take.
pub fn env_var(name: &str) -> Option<String> {
    std::env::var(name).ok()
}

/// Where the settings file is, or `None` without a home directory.
pub fn path() -> Option<PathBuf> {
    path_with(env_var)
}

pub fn path_with(env: impl Fn(&str) -> Option<String>) -> Option<PathBuf> {
    let set = |name: &str| env(name).filter(|v| !v.is_empty());
    if let Some(file) = set(PATH_VAR) {
        return Some(PathBuf::from(file));
    }
    let dir = if cfg!(windows) {
        PathBuf::from(set("APPDATA")?)
    } else {
        match set("XDG_CONFIG_HOME").map(PathBuf::from) {
            Some(dir) if dir.is_absolute() => dir,
            _ => PathBuf::from(set("HOME")?).join(".config"),
        }
    };
    Some(dir.join(DIR_NAME).join(FILE_NAME))
}

/// The user's settings; empty without a file or a home directory.
pub fn load() -> Result<Settings, Error> {
    match path() {
        Some(path) => load_from(&path),
        None => Ok(Settings::default()),
    }
}

pub fn load_from(path: &Path) -> Result<Settings, Error> {
    match fs::read_to_string(path) {
        Ok(text) => parse(&text).map_err(|e| Error::Parse(path.to_owned(), e)),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(Settings::default()),
        Err(e) => Err(Error::Io(path.to_owned(), e)),
    }
}

pub fn parse(text: &str) -> Result<Settings, String> {
    let settings: Settings = toml::from_str(text).map_err(|e| e.message().trim().to_owned())?;
    if let Some(url) = settings
        .providers
        .openai
        .as_ref()
        .and_then(|o| nonempty(&o.base_url))
        && !(url.starts_with("http://") || url.starts_with("https://"))
    {
        return Err(format!(
            "providers.openai.base_url must start with http:// or https://, not {url:?}"
        ));
    }
    Ok(settings)
}

fn nonempty(value: &Option<String>) -> Option<&str> {
    value.as_deref().filter(|v| !v.is_empty())
}

impl Settings {
    /// OpenAI with its key, or `None` when no key is set.
    pub fn openai(&self) -> Option<OpenAi> {
        self.openai_with(env_var)
    }

    pub fn openai_with(&self, env: impl Fn(&str) -> Option<String>) -> Option<OpenAi> {
        let file = self.providers.openai.clone().unwrap_or_default();
        let api_key = env(OPENAI_KEY_VAR)
            .filter(|v| !v.is_empty())
            .or_else(|| nonempty(&file.api_key).map(str::to_owned))?;
        Some(OpenAi {
            api_key,
            base_url: nonempty(&file.base_url)
                .unwrap_or(OPENAI_BASE_URL)
                .trim_end_matches('/')
                .to_owned(),
            organization: nonempty(&file.organization).map(str::to_owned),
            project: nonempty(&file.project).map(str::to_owned),
            image_model: nonempty(&file.image_model)
                .unwrap_or(OPENAI_IMAGE_MODEL)
                .to_owned(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn env<'a>(vars: &'a [(&'a str, &'a str)]) -> impl Fn(&str) -> Option<String> + 'a {
        move |name| {
            vars.iter()
                .find(|(k, _)| *k == name)
                .map(|(_, v)| v.to_string())
        }
    }

    #[test]
    fn path_prefers_explicit_file() {
        let path = path_with(env(&[(PATH_VAR, "/x/s.toml"), ("HOME", "/home/u")]));
        assert_eq!(path, Some(PathBuf::from("/x/s.toml")));
    }

    #[cfg(not(windows))]
    #[test]
    fn path_uses_xdg_then_home() {
        let xdg = path_with(env(&[("XDG_CONFIG_HOME", "/cfg"), ("HOME", "/home/u")]));
        assert_eq!(xdg, Some(PathBuf::from("/cfg/assetc/settings.toml")));
        let relative = path_with(env(&[("XDG_CONFIG_HOME", "cfg"), ("HOME", "/home/u")]));
        assert_eq!(
            relative,
            Some(PathBuf::from("/home/u/.config/assetc/settings.toml"))
        );
        assert_eq!(path_with(env(&[(PATH_VAR, "")])), None);
    }

    #[test]
    fn missing_file_is_empty() {
        let dir = tempfile::tempdir().unwrap();
        let settings = load_from(&dir.path().join("settings.toml")).unwrap();
        assert_eq!(settings, Settings::default());
        assert_eq!(settings.openai_with(env(&[])), None);
    }

    #[test]
    fn reads_openai() {
        let settings = parse(
            r#"
            [providers.openai]
            api_key = "sk-file"
            base_url = "http://localhost:8080/v1/"
            organization = "org-1"
            project = ""
            "#,
        )
        .unwrap();
        let openai = settings.openai_with(env(&[])).unwrap();
        assert_eq!(openai.api_key, "sk-file");
        assert_eq!(openai.base_url, "http://localhost:8080/v1");
        assert_eq!(openai.organization.as_deref(), Some("org-1"));
        assert_eq!(openai.project, None);
        assert_eq!(openai.image_model, OPENAI_IMAGE_MODEL);
    }

    #[test]
    fn environment_key_wins() {
        let settings = parse("[providers.openai]\napi_key = \"sk-file\"").unwrap();
        let openai = settings
            .openai_with(env(&[(OPENAI_KEY_VAR, "sk-env")]))
            .unwrap();
        assert_eq!(openai.api_key, "sk-env");
        assert_eq!(openai.base_url, OPENAI_BASE_URL);
        let empty = settings.openai_with(env(&[(OPENAI_KEY_VAR, "")])).unwrap();
        assert_eq!(empty.api_key, "sk-file");
        let only_env = Settings::default()
            .openai_with(env(&[(OPENAI_KEY_VAR, "sk-env")]))
            .unwrap();
        assert_eq!(only_env.api_key, "sk-env");
    }

    #[test]
    fn no_key_is_not_configured() {
        let settings = parse("[providers.openai]\nproject = \"proj_1\"").unwrap();
        assert_eq!(settings.openai_with(env(&[])), None);
    }

    #[test]
    fn rejects_unknown_and_bad_values() {
        assert!(parse("[providers.openia]").is_err());
        assert!(parse("[providers.openai]\napikey = \"x\"").is_err());
        assert!(parse("[providers.openai]\napi_key = 1").is_err());
        assert!(parse("[providers.openai]\nbase_url = \"api.openai.com\"").is_err());
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.toml");
        fs::write(&path, "providers = 1").unwrap();
        let err = load_from(&path).unwrap_err().to_string();
        assert!(err.starts_with(&path.display().to_string()), "{err}");
    }

    #[test]
    fn debug_hides_keys() {
        let settings = parse("[providers.openai]\napi_key = \"sk-secret\"").unwrap();
        assert!(!format!("{settings:?}").contains("sk-secret"));
        let openai = settings.openai_with(env(&[])).unwrap();
        assert!(!format!("{openai:?}").contains("sk-secret"));
    }
}
