//! The optional `config.toml`. See the spec, "Config file".

use std::path::PathBuf;

use ratatui::style::Color;
use serde::Deserialize;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Config {
    pub editor_width_percent: u16,
    pub accent: Color,
    pub border: Color,
    pub error: Color,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            editor_width_percent: 66,
            accent: Color::Cyan,
            border: Color::DarkGray,
            error: Color::Red,
        }
    }
}

#[derive(Deserialize, Default)]
#[serde(deny_unknown_fields)]
struct File {
    #[serde(default)]
    layout: Layout,
    #[serde(default)]
    theme: Theme,
}

#[derive(Deserialize, Default)]
#[serde(deny_unknown_fields)]
struct Layout {
    editor_width_percent: Option<u16>,
}

#[derive(Deserialize, Default)]
#[serde(deny_unknown_fields)]
struct Theme {
    accent: Option<String>,
    border: Option<String>,
    error: Option<String>,
}

impl Config {
    /// Parses config text. Any unknown key or bad value is an error: the
    /// caller then falls back to the defaults.
    ///
    /// # Errors
    /// A one-line description of the problem.
    pub fn parse(text: &str) -> Result<Self, String> {
        let file: File = toml::from_str(text).map_err(|e| e.message().to_string())?;
        let mut config = Self::default();
        if let Some(percent) = file.layout.editor_width_percent {
            if !(20..=90).contains(&percent) {
                return Err("editor_width_percent must be between 20 and 90".into());
            }
            config.editor_width_percent = percent;
        }
        let color = |value: Option<String>, slot: &mut Color| -> Result<(), String> {
            if let Some(name) = value {
                *slot = name
                    .parse()
                    .map_err(|_| format!("unknown color \"{name}\""))?;
            }
            Ok(())
        };
        color(file.theme.accent, &mut config.accent)?;
        color(file.theme.border, &mut config.border)?;
        color(file.theme.error, &mut config.error)?;
        Ok(config)
    }

    /// Where the config file lives: `$XDG_CONFIG_HOME/log-vault/config.toml`,
    /// or `~/.config/log-vault/config.toml`.
    #[must_use]
    pub fn path() -> Option<PathBuf> {
        let base = std::env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".config")))?;
        Some(base.join("log-vault").join("config.toml"))
    }

    /// The database file used when none is given on the command line:
    /// `$XDG_DATA_HOME/log-vault/log-vault.db`, or
    /// `~/.local/share/log-vault/log-vault.db`. Not in Downloads, Desktop or
    /// Documents, which macOS blocks for terminal apps.
    #[must_use]
    pub fn default_database() -> Option<PathBuf> {
        let base = std::env::var_os("XDG_DATA_HOME")
            .map(PathBuf::from)
            .or_else(|| {
                std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".local/share"))
            })?;
        Some(base.join("log-vault").join("log-vault.db"))
    }

    /// Creates the database folder (and missing parents) readable only by you.
    ///
    /// # Errors
    /// If the folder can't be created.
    pub fn create_private_folder(folder: &std::path::Path) -> std::io::Result<()> {
        let mut builder = std::fs::DirBuilder::new();
        builder.recursive(true);
        #[cfg(unix)]
        std::os::unix::fs::DirBuilderExt::mode(&mut builder, 0o700);
        builder.create(folder)
    }

    /// Loads the config file. Missing file: defaults. Broken file: defaults
    /// plus a warning to show.
    #[must_use]
    pub fn load() -> (Self, Option<String>) {
        let Some(text) = Self::path().and_then(|path| std::fs::read_to_string(path).ok()) else {
            return (Self::default(), None);
        };
        match Self::parse(&text) {
            Ok(config) => (config, None),
            Err(problem) => (
                Self::default(),
                Some(format!("config.toml ignored: {problem}")),
            ),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_or_rejects() {
        assert_eq!(Config::parse(""), Ok(Config::default()));
        let config =
            Config::parse("[layout]\neditor_width_percent = 50\n[theme]\naccent = \"#ff0000\"")
                .unwrap();
        assert_eq!(
            (config.editor_width_percent, config.accent),
            (50, Color::Rgb(255, 0, 0))
        );
        assert!(Config::parse("[layout]\neditor_width_percent = 5").is_err());
        assert!(Config::parse("[theme]\naccent = \"not a color\"").is_err());
        assert!(Config::parse("[theme]\nunknown = 1").is_err());
    }

    #[cfg(unix)]
    #[test]
    fn database_folder_is_private() {
        use std::os::unix::fs::PermissionsExt;
        let base = std::env::temp_dir().join(format!("lv-folder-{}", std::process::id()));
        let folder = base.join("log-vault");
        Config::create_private_folder(&folder).unwrap();
        let mode = |p: &std::path::Path| std::fs::metadata(p).unwrap().permissions().mode() & 0o777;
        let modes = (mode(&base), mode(&folder));
        std::fs::remove_dir_all(&base).unwrap();
        assert_eq!(modes, (0o700, 0o700));
    }
}
