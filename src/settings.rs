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
pub const OPENAI_IMAGE_MODEL: &str = "gpt-image-2.5-sunburst";

pub const GEMINI_KEY_VAR: &str = "GEMINI_API_KEY";
pub const GEMINI_BASE_URL: &str = "https://generativelanguage.googleapis.com/v1beta";
pub const GEMINI_IMAGE_MODEL: &str = "gemini-nano-banana-3";

#[derive(Debug, Default, Clone, PartialEq, Eq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Settings {
    pub providers: Providers,
}

#[derive(Debug, Default, Clone, PartialEq, Eq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Providers {
    pub openai: Option<OpenAiSettings>,
    pub gemini: Option<GeminiSettings>,
}

/// `[providers.gemini]` as written.
#[derive(Default, Clone, PartialEq, Eq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct GeminiSettings {
    pub api_key: Option<String>,
    pub base_url: Option<String>,
    pub image_model: Option<String>,
}

impl fmt::Debug for GeminiSettings {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("GeminiSettings")
            .field("api_key", &self.api_key.as_ref().map(|_| "***"))
            .field("base_url", &self.base_url)
            .field("image_model", &self.image_model)
            .finish()
    }
}

/// A configured Gemini provider: its key from the environment or the file.
#[derive(Clone, PartialEq, Eq)]
pub struct Gemini {
    pub api_key: String,
    /// Without a trailing `/`.
    pub base_url: String,
    pub image_model: String,
}

impl fmt::Debug for Gemini {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Gemini")
            .field("api_key", &"***")
            .field("base_url", &self.base_url)
            .field("image_model", &self.image_model)
            .finish()
    }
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
    let urls = [
        (
            "openai",
            settings
                .providers
                .openai
                .as_ref()
                .and_then(|o| nonempty(&o.base_url)),
        ),
        (
            "gemini",
            settings
                .providers
                .gemini
                .as_ref()
                .and_then(|g| nonempty(&g.base_url)),
        ),
    ];
    for (provider, url) in urls {
        if let Some(url) = url
            && !(url.starts_with("http://") || url.starts_with("https://"))
        {
            return Err(format!(
                "providers.{provider}.base_url must start with http:// or https://, not {url:?}"
            ));
        }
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

    /// Gemini with its key, or `None` when no key is set.
    pub fn gemini(&self) -> Option<Gemini> {
        self.gemini_with(env_var)
    }

    pub fn gemini_with(&self, env: impl Fn(&str) -> Option<String>) -> Option<Gemini> {
        let file = self.providers.gemini.clone().unwrap_or_default();
        let api_key = env(GEMINI_KEY_VAR)
            .filter(|v| !v.is_empty())
            .or_else(|| nonempty(&file.api_key).map(str::to_owned))?;
        Some(Gemini {
            api_key,
            base_url: nonempty(&file.base_url)
                .unwrap_or(GEMINI_BASE_URL)
                .trim_end_matches('/')
                .to_owned(),
            image_model: nonempty(&file.image_model)
                .unwrap_or(GEMINI_IMAGE_MODEL)
                .to_owned(),
        })
    }
}

/// The `[providers.openai]` keys.
#[cfg(test)]
const OPENAI_KEYS: [&str; 5] = [
    "api_key",
    "base_url",
    "organization",
    "project",
    "image_model",
];

impl OpenAiSettings {
    pub fn get(&self, key: &str) -> Option<&str> {
        match key {
            "api_key" => self.api_key.as_deref(),
            "base_url" => self.base_url.as_deref(),
            "organization" => self.organization.as_deref(),
            "project" => self.project.as_deref(),
            "image_model" => self.image_model.as_deref(),
            _ => None,
        }
    }
}

impl GeminiSettings {
    pub fn get(&self, key: &str) -> Option<&str> {
        match key {
            "api_key" => self.api_key.as_deref(),
            "base_url" => self.base_url.as_deref(),
            "image_model" => self.image_model.as_deref(),
            _ => None,
        }
    }
}

/// `text` (a settings file, maybe empty) with `[providers.openai]` set to `openai`; see
/// `with_provider`.
#[cfg(test)]
fn with_openai(text: &str, openai: &OpenAiSettings) -> Result<String, String> {
    let values: Vec<(&str, Option<&str>)> =
        OPENAI_KEYS.iter().map(|&k| (k, openai.get(k))).collect();
    with_provider(text, "openai", &values)
}

/// `text` (a settings file, maybe empty) with `[providers.<provider>]` set to `values`:
/// empty values remove their key, and an empty table goes. Comments and other keys are kept.
pub fn with_provider(
    text: &str,
    provider: &str,
    values: &[(&str, Option<&str>)],
) -> Result<String, String> {
    let mut doc: toml_edit::DocumentMut = text
        .parse()
        .map_err(|e: toml_edit::TomlError| e.message().trim().to_owned())?;
    let providers = doc
        .entry("providers")
        .or_insert_with(|| {
            let mut t = toml_edit::Table::new();
            t.set_implicit(true);
            toml_edit::Item::Table(t)
        })
        .as_table_like_mut()
        .ok_or("providers must be a table")?;
    let table = providers
        .entry(provider)
        .or_insert(toml_edit::table())
        .as_table_like_mut()
        .ok_or(format!("providers.{provider} must be a table"))?;
    for &(key, value) in values {
        match value.filter(|v| !v.is_empty()) {
            Some(value) => {
                table.insert(key, toml_edit::value(value));
            }
            None => {
                table.remove(key);
            }
        }
    }
    // Comments written above a removed table stay, at the end of the file.
    let mut kept = String::new();
    if table.is_empty()
        && let Some(toml_edit::Item::Table(t)) = providers.remove(provider)
    {
        kept += t.decor().prefix().and_then(|p| p.as_str()).unwrap_or("");
    }
    if providers.is_empty() {
        doc.remove("providers");
    }
    if !kept.trim().is_empty() {
        let trailing = doc.trailing().as_str().unwrap_or("").to_owned();
        doc.set_trailing(format!("{trailing}{kept}"));
    }
    let text = doc.to_string();
    parse(&text)?;
    Ok(text)
}

/// Writes `text` to the settings file at `path`, creating its folder; on Unix readable by its
/// owner only.
pub fn write(path: &Path, text: &str) -> Result<(), String> {
    use std::io::Write;
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    }
    let mut options = fs::OpenOptions::new();
    options.write(true).create(true).truncate(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
        options.mode(0o600);
        // An existing file keeps its mode on open: narrow it before writing the key.
        if path.exists() {
            fs::set_permissions(path, fs::Permissions::from_mode(0o600))
                .map_err(|e| format!("{}: {e}", path.display()))?;
        }
    }
    let mut file = options
        .open(path)
        .map_err(|e| format!("{}: {e}", path.display()))?;
    file.write_all(text.as_bytes())
        .map_err(|e| format!("{}: {e}", path.display()))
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
    fn writes_openai_keeping_the_rest() {
        let text = "# mine\n[providers.openai]\napi_key = \"old\" # key\nproject = \"p\"\n";
        let openai = OpenAiSettings {
            api_key: Some("sk-new".into()),
            base_url: Some("http://localhost:1234/v1".into()),
            ..Default::default()
        };
        let out = with_openai(text, &openai).unwrap();
        assert!(out.starts_with("# mine\n"), "{out}");
        let read = parse(&out).unwrap().providers.openai.unwrap();
        assert_eq!(read, openai);
        assert_eq!(
            with_openai(text, &OpenAiSettings::default())
                .unwrap()
                .trim(),
            "# mine"
        );
        let fresh = with_openai("", &openai).unwrap();
        assert!(fresh.starts_with("[providers.openai]"), "{fresh}");
        let bad = OpenAiSettings {
            base_url: Some("localhost".into()),
            ..Default::default()
        };
        assert!(with_openai("", &bad).is_err());
    }

    #[test]
    fn writes_private_files() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("assetc/settings.toml");
        write(&path, "a = 1\n").unwrap();
        assert_eq!(fs::read_to_string(&path).unwrap(), "a = 1\n");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = fs::metadata(&path).unwrap().permissions().mode();
            assert_eq!(mode & 0o777, 0o600);
        }
    }

    #[test]
    fn reads_gemini() {
        let settings = parse("[providers.gemini]\napi_key = \"g-file\"").unwrap();
        let gemini = settings.gemini_with(env(&[])).unwrap();
        assert_eq!(gemini.api_key, "g-file");
        assert_eq!(gemini.base_url, GEMINI_BASE_URL);
        assert_eq!(gemini.image_model, GEMINI_IMAGE_MODEL);
        let env_key = settings
            .gemini_with(env(&[(GEMINI_KEY_VAR, "g-env")]))
            .unwrap();
        assert_eq!(env_key.api_key, "g-env");
        assert_eq!(Settings::default().gemini_with(env(&[])), None);
        assert!(parse("[providers.gemini]\nbase_url = \"x\"").is_err());
        let text =
            with_provider("", "gemini", &[("api_key", Some("k")), ("base_url", None)]).unwrap();
        assert_eq!(
            parse(&text)
                .unwrap()
                .providers
                .gemini
                .unwrap()
                .api_key
                .as_deref(),
            Some("k")
        );
    }

    #[test]
    fn debug_hides_keys() {
        let settings = parse("[providers.openai]\napi_key = \"sk-secret\"").unwrap();
        assert!(!format!("{settings:?}").contains("sk-secret"));
        let openai = settings.openai_with(env(&[])).unwrap();
        assert!(!format!("{openai:?}").contains("sk-secret"));
    }
}
