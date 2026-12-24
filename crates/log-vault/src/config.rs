//! The optional `config.toml`. See docs/manual.md, "Config file".

use std::fmt;
use std::path::{Path, PathBuf};

use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::style::Color;
use serde::Deserialize;

/// The colours the options screen steps through, as written in the file.
pub const COLORS: [&str; 16] = [
    "black",
    "red",
    "green",
    "yellow",
    "blue",
    "magenta",
    "cyan",
    "gray",
    "darkgray",
    "lightred",
    "lightgreen",
    "lightyellow",
    "lightblue",
    "lightmagenta",
    "lightcyan",
    "white",
];

/// Ctrl + these letters already do something (or are how a terminal sends
/// Tab, Enter and Backspace), so they can't be given to undo, redo or task.
const TAKEN: &str = "qfocxyaekjimhb";

/// Letters NAV mode already uses, so the search key can't be one of them.
const NAV_LETTERS: &str = "rgou";

/// Checks a letter for the search key: one plain letter, pressed in NAV mode.
///
/// # Errors
/// Says why it can't be used.
pub fn search_key(letter: char) -> Result<char, String> {
    if !letter.is_ascii_lowercase() {
        Err("The search key must be one letter, a to z".into())
    } else if NAV_LETTERS.contains(letter) {
        Err(format!("{letter} is already used"))
    } else {
        Ok(letter)
    }
}

/// Which long text continues on the next row instead of being cut with `…`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "four independent on/off settings, one per key of [wrap]"
)]
pub struct Wrap {
    pub blocks: bool,
    pub focused_block: bool,
    /// Page names in the titles of the boxes.
    pub titles: bool,
    /// Names in the pages list.
    pub pages_list: bool,
}

/// The key held down with the letter.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Modifier {
    Ctrl,
    Alt,
    /// The Cmd key of a Mac (Super or Win elsewhere). It only reaches the
    /// app in terminals that report it.
    Cmd,
}

/// A key for an action: Ctrl, Alt or Cmd plus a letter. Cmd may have Shift.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KeyBind {
    pub modifier: Modifier,
    pub shift: bool,
    pub letter: char,
}

impl KeyBind {
    /// Always undo and redo as well, where the terminal sends them.
    pub const CMD_UNDO: Self = Self::new(Modifier::Cmd, false, 'z');
    pub const CMD_REDO: Self = Self::new(Modifier::Cmd, true, 'z');

    const fn new(modifier: Modifier, shift: bool, letter: char) -> Self {
        Self {
            modifier,
            shift,
            letter,
        }
    }

    const fn ctrl(letter: char) -> Self {
        Self::new(Modifier::Ctrl, false, letter)
    }

    /// Reads `ctrl-z`, `alt-z`, `cmd-z` or `cmd-shift-z`.
    ///
    /// # Errors
    /// Says what is wrong with it.
    pub fn parse(text: &str) -> Result<Self, String> {
        let lower = text.trim().to_lowercase();
        let mut parts: Vec<&str> = lower.split('-').collect();
        let letter = parts.pop().unwrap_or("");
        let (modifier, shift) = match parts[..] {
            ["ctrl"] => (Modifier::Ctrl, false),
            ["alt"] => (Modifier::Alt, false),
            ["cmd"] => (Modifier::Cmd, false),
            ["cmd", "shift"] => (Modifier::Cmd, true),
            _ => {
                return Err(format!(
                    "\"{text}\" is not a key like ctrl-z, alt-z, cmd-z or cmd-shift-z"
                ));
            }
        };
        let mut letters = letter.chars();
        match (letters.next(), letters.next()) {
            (Some(letter), None) if letter.is_ascii_lowercase() => {
                Self::new(modifier, shift, letter).allowed()
            }
            _ => Err(format!("\"{text}\" must end in one letter")),
        }
    }

    /// The modifier, Shift and letter of a key press, if it is a letter
    /// with exactly one of Ctrl, Alt and Cmd.
    fn read(key: KeyEvent) -> Option<Self> {
        let KeyCode::Char(c) = key.code else {
            return None;
        };
        let modifier = match key.modifiers.difference(KeyModifiers::SHIFT) {
            KeyModifiers::CONTROL => Modifier::Ctrl,
            KeyModifiers::ALT => Modifier::Alt,
            KeyModifiers::SUPER => Modifier::Cmd,
            _ => return None,
        };
        // Shift comes as a modifier or as a capital letter, by terminal.
        let shift = key.modifiers.contains(KeyModifiers::SHIFT) || c.is_ascii_uppercase();
        c.is_ascii_alphabetic()
            .then(|| Self::new(modifier, shift, c.to_ascii_lowercase()))
    }

    /// The key that was pressed, if it can be used for an action.
    ///
    /// # Errors
    /// Says why it can't.
    pub fn pressed(key: KeyEvent) -> Result<Self, String> {
        match Self::read(key) {
            // Many terminals send the same for Ctrl-Z and Ctrl-Shift-Z.
            Some(bind) if bind.shift && bind.modifier != Modifier::Cmd => {
                Err("Shift only works together with Cmd".into())
            }
            Some(bind) => bind.allowed(),
            None => Err("Use Ctrl, Alt or Cmd with a letter".into()),
        }
    }

    fn allowed(self) -> Result<Self, String> {
        if self.modifier == Modifier::Ctrl && TAKEN.contains(self.letter) {
            return Err(format!("{} is already used", self.label()));
        }
        Ok(self)
    }

    #[must_use]
    pub fn matches(self, key: KeyEvent) -> bool {
        Self::read(key) == Some(self)
    }

    /// As shown on screen: `Ctrl-Z`, `Cmd-Shift-Z`.
    #[must_use]
    pub fn label(self) -> String {
        let modifier = match self.modifier {
            Modifier::Ctrl => "Ctrl",
            Modifier::Alt => "Alt",
            Modifier::Cmd => "Cmd",
        };
        let shift = if self.shift { "Shift-" } else { "" };
        format!("{modifier}-{shift}{}", self.letter.to_ascii_uppercase())
    }
}

/// As written in the file: `ctrl-z`.
impl fmt::Display for KeyBind {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "{}", self.label().to_lowercase())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Config {
    pub editor_width_percent: u16,
    pub accent: Color,
    pub border: Color,
    pub error: Color,
    pub wrap: Wrap,
    pub undo: KeyBind,
    pub redo: KeyBind,
    /// Moves a block to its next task state.
    pub task: KeyBind,
    /// Task tracking: the task key and the box with the states.
    pub tasks: bool,
    /// The letter that opens search in NAV mode.
    pub search: char,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            editor_width_percent: 66,
            accent: Color::Cyan,
            border: Color::DarkGray,
            error: Color::Red,
            wrap: Wrap {
                blocks: true,
                focused_block: true,
                titles: false,
                pages_list: false,
            },
            undo: KeyBind::ctrl('z'),
            redo: KeyBind::ctrl('r'),
            task: KeyBind::ctrl('t'),
            tasks: true,
            search: 'f',
        }
    }
}

/// A value to write into the config file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Setting {
    Bool(bool),
    Number(u16),
    Text(String),
}

/// One changed setting: `[table]`, `key`, and its new value.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Change {
    pub table: &'static str,
    pub key: &'static str,
    pub value: Setting,
}

#[derive(Deserialize, Default)]
#[serde(deny_unknown_fields)]
struct File {
    #[serde(default)]
    layout: Layout,
    #[serde(default)]
    theme: Theme,
    #[serde(default)]
    wrap: WrapFile,
    #[serde(default)]
    tasks: Tasks,
    #[serde(default)]
    keys: Keys,
}

#[derive(Deserialize, Default)]
#[serde(deny_unknown_fields)]
struct Tasks {
    enabled: Option<bool>,
}

#[derive(Deserialize, Default)]
#[serde(deny_unknown_fields)]
struct WrapFile {
    blocks: Option<bool>,
    focused_block: Option<bool>,
    titles: Option<bool>,
    pages_list: Option<bool>,
}

#[derive(Deserialize, Default)]
#[serde(deny_unknown_fields)]
struct Keys {
    undo: Option<String>,
    redo: Option<String>,
    task: Option<String>,
    search: Option<String>,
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
        let wrap = &mut config.wrap;
        wrap.blocks = file.wrap.blocks.unwrap_or(wrap.blocks);
        wrap.focused_block = file.wrap.focused_block.unwrap_or(wrap.focused_block);
        wrap.titles = file.wrap.titles.unwrap_or(wrap.titles);
        wrap.pages_list = file.wrap.pages_list.unwrap_or(wrap.pages_list);
        if let Some(key) = file.keys.undo {
            config.undo = KeyBind::parse(&key)?;
        }
        if let Some(key) = file.keys.redo {
            config.redo = KeyBind::parse(&key)?;
        }
        if let Some(key) = file.keys.task {
            config.task = KeyBind::parse(&key)?;
        }
        config.tasks = file.tasks.enabled.unwrap_or(config.tasks);
        if let Some(key) = file.keys.search {
            let mut letters = key.chars();
            config.search = match (letters.next(), letters.next()) {
                (Some(letter), None) => search_key(letter)?,
                _ => return Err("The search key must be one letter, a to z".into()),
            };
        }
        if config.undo == config.redo || config.task == config.undo || config.task == config.redo {
            return Err("undo, redo and task must be three different keys".into());
        }
        Ok(config)
    }

    /// The text of a config file with one setting changed. Everything else
    /// (comments, spacing, order, other settings) stays byte for byte.
    ///
    /// # Errors
    /// The text is not valid TOML, or not a config the app accepts.
    pub fn edit(text: &str, change: &Change) -> Result<String, String> {
        let broken = || "config.toml has a mistake. Fix it there first".to_string();
        let mut file: toml_edit::DocumentMut = text.parse().map_err(|_| broken())?;
        let new: toml_edit::Value = match &change.value {
            Setting::Bool(value) => (*value).into(),
            Setting::Number(value) => i64::from(*value).into(),
            Setting::Text(value) => value.as_str().into(),
        };
        if !file.contains_key(change.table) {
            // A new table goes at the end, after any comments that close the file.
            let mut table = toml_edit::Table::new();
            let closing = file.trailing().as_str().unwrap_or("").to_string();
            if !closing.is_empty() {
                table.decor_mut().set_prefix(format!("{closing}\n"));
                file.set_trailing("");
            }
            file.insert(change.table, toml_edit::Item::Table(table));
        }
        let table = file
            .get_mut(change.table)
            .and_then(toml_edit::Item::as_table_like_mut)
            .ok_or_else(broken)?;
        match table.get_mut(change.key).map(toml_edit::Item::as_value_mut) {
            // Keep what is written around the old value, e.g. a comment after it.
            Some(Some(old)) => {
                let around = old.decor().clone();
                *old = new;
                *old.decor_mut() = around;
            }
            Some(None) => return Err(broken()),
            None => {
                table.insert(change.key, toml_edit::value(new));
            }
        }
        // A file the app would refuse at the next start is left alone too:
        // the change would be lost there without a word.
        let text = file.to_string();
        Self::parse(&text).map_err(|problem| format!("config.toml has a mistake: {problem}"))?;
        Ok(text)
    }

    /// Changes one setting in the config file, creating the file if needed.
    ///
    /// # Errors
    /// The file can't be read as TOML, or can't be written.
    pub fn write(path: &Path, change: &Change) -> Result<(), String> {
        let text = match std::fs::read_to_string(path) {
            Ok(text) => text,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => String::new(),
            Err(error) => return Err(format!("Can't read config.toml: {error}")),
        };
        let text = Self::edit(&text, change)?;
        let written = path
            .parent()
            .map_or(Ok(()), std::fs::create_dir_all)
            .and_then(|()| std::fs::write(path, text));
        written.map_err(|error| format!("Can't write config.toml: {error}"))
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

        let config = Config::parse("[wrap]\ntitles = true\n[keys]\nundo = \"alt-u\"").unwrap();
        assert!(config.wrap.titles && config.wrap.blocks);
        assert_eq!(
            (config.undo.label(), config.redo.label()),
            ("Alt-U".into(), "Ctrl-R".into())
        );
        let config = Config::parse("[keys]\nundo = \"cmd-z\"\nredo = \"Cmd-Shift-Z\"").unwrap();
        assert_eq!(
            (config.undo, config.redo),
            (KeyBind::CMD_UNDO, KeyBind::CMD_REDO)
        );
        assert_eq!(config.redo.to_string(), "cmd-shift-z");
        let config = Config::parse("[tasks]\nenabled = false\n[keys]\ntask = \"alt-t\"").unwrap();
        assert_eq!((config.tasks, config.task.label()), (false, "Alt-T".into()));
        assert_eq!(Config::parse("[keys]\nsearch = \"s\"").unwrap().search, 's');
        for bad in [
            "undo = \"ctrl-q\"",
            "undo = \"z\"",
            "undo = \"ctrl-zz\"",
            "undo = \"ctrl-shift-z\"",
            "undo = \"ctrl-r\"",
            "undo = \"ctrl-t\"",
            "task = \"ctrl-z\"",
            "task = \"ctrl-r\"",
            "search = \"g\"",
            "search = \"u\"",
            "search = \"ff\"",
            "search = \"F\"",
        ] {
            assert!(Config::parse(&format!("[keys]\n{bad}")).is_err(), "{bad}");
        }
    }

    #[test]
    fn changing_a_setting_keeps_the_rest_of_the_file() {
        let change = |table, key, value| Change { table, key, value };
        let wrap = change("wrap", "blocks", Setting::Bool(false));
        // However the setting is written, only its value changes.
        for (before, after) in [
            (
                "# mine\n[wrap]   # how text wraps\nblocks = true  # long lines\n\ntitles=false\n",
                "# mine\n[wrap]   # how text wraps\nblocks = false  # long lines\n\ntitles=false\n",
            ),
            (
                "wrap.blocks = true # dotted\n",
                "wrap.blocks = false # dotted\n",
            ),
            (
                "wrap = { titles = true, blocks = true } # inline\n",
                "wrap = { titles = true, blocks = false } # inline\n",
            ),
            // Not there yet: added under its table.
            (
                "[wrap]\ntitles = true\n",
                "[wrap]\ntitles = true\nblocks = false\n",
            ),
            (
                "# only a comment\n",
                "# only a comment\n\n[wrap]\nblocks = false\n",
            ),
            ("", "[wrap]\nblocks = false\n"),
        ] {
            assert_eq!(
                Config::edit(before, &wrap).as_deref(),
                Ok(after),
                "{before}"
            );
        }
        let text = Config::edit(
            "",
            &change("layout", "editor_width_percent", Setting::Number(50)),
        );
        let text = Config::edit(
            &text.unwrap(),
            &change("keys", "undo", Setting::Text("alt-u".into())),
        );
        let config = Config::parse(&text.unwrap()).unwrap();
        assert_eq!(
            (config.editor_width_percent, config.undo.label()),
            (50, "Alt-U".into())
        );

        // A file with a mistake is never written over.
        assert!(Config::edit("[wrap\nblocks = true", &wrap).is_err());
        assert!(Config::edit("wrap = 3", &wrap).is_err());
        assert!(Config::edit("[theme]\nunknown = 1", &wrap).is_err());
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
